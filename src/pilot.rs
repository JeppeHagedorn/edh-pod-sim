//! Decisions. The default pilot knows no deck: it tries every legal play on a copy of the game and keeps the one with
//! the best `score`. `Mc` adds Monte Carlo on top for the seats that use it: the best few plays are played out with
//! the default pilot from positions where the hidden cards are reshuffled.
use crate::db::*;
use crate::game::*;
use crate::say;
use std::cmp::Reverse;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Player(u8),
    Perm(usize),
}

#[derive(Clone, Copy)]
pub struct Mc {
    /// bit per seat
    pub seats: u8,
    pub rollouts: u32,
    /// how many plays are compared (the default pilot's best ones, passing included)
    pub top: usize,
    /// rounds played before the position is scored
    pub rounds: u32,
}

/// A play must improve the score by this much.
const EPS: f32 = 0.05;

/// More permanents than this in all and probes cut corners.
const BIG: usize = 60;
/// ... and with so many (a free loop that makes creatures in every combat) a turn would take hours: every choice in an attack is the first one,
/// nobody plays anything during combat, only the `AGAIN` largest attacks and none are looked at, and there is no more than one further combat.
pub(crate) const MOB: usize = 400;
/// With so many permanents in all an ability that has been used `AGAIN` times this phase isn't used again: whoever makes creatures without end has enough of them,
/// and each trial of an attack takes seconds.
const HEAP: usize = 150;
const AGAIN: usize = 3;
/// An Equipment moves at most this often in a main phase.
const WORN: usize = 3;
/// The score of a won game.
const WON: f32 = 1e6;
/// How many copies may be made within one copy: with dozens of triggers waiting, trials within trials would never end.
const TRIAL_LIMIT: u32 = 60;
/// How much more an attack has to bring for a removal spell to go on a small blocker (`removal_for_mana`): about a card.
const OPENS: f32 = 4.0;
/// A card that only stands in for another one (`Rules::filler`).
const FILLER: f32 = 0.6;
/// A card in a hand that nobody sees, and how much less than their share the worst cards of it are worth (`Game::blind_loss`).
const UNSEEN: f32 = 1.75;
const WORST: f32 = 0.17;
/// A card drawn into an empty hand (a little more for each card there).
const FRESH: f32 = 1.49;
/// The same for the eighth card and those after it.
const SURPLUS: f32 = 0.4;
thread_local! { pub(crate) static TRIALS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
// permanents copied so far: how much work a search has been (not a clock, so that a seed always gives the same game)
thread_local! { pub(crate) static COPIED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
// the same for boards worked out again (`refresh`): what the copies then do can be far more than making them (a noted spell for each hit)
thread_local! { pub(crate) static WORKED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
pub(crate) fn life_value(l: i32) -> f32 {
    3.0 * (l.max(0) as f32).sqrt()
}

impl Game {
    pub fn probe(&self) -> Game {
        let mut g = self.shallow();
        g.depth += 1;
        TRIALS.with(|t| t.set(if self.depth == 0 { 0 } else { t.get() + 1 }));
        COPIED.with(|t| t.set(t.get() + self.bf.len() as u64));
        g.hidden = true;
        g.mc = None;
        g.rng.0 ^= 0xD1B54A32D192ED03;
        g
    }

    // ---- evaluation
    pub fn creature_value(&self, i: usize) -> f32 {
        let v = self.creature_worth(i);
        if self.any.gifts { self.weighed(i, v).max(0.1) } else { v }
    }
    /// What `creature_value` leaves out: how far below that it is, for its burden.
    pub(crate) fn below(&self, i: usize) -> f32 { (self.weighed(i, self.creature_worth(i)) - 0.1).min(0.0) }
    /// (without what it does to its controller)
    pub(crate) fn creature_worth(&self, i: usize) -> f32 {
        let m = &self.bf[i];
        // --- names3 (abilities that are back when the turn ends)
        let dulled = m.dulled();
        let k = (m.kw | m.lost | if dulled { self.hot(m.card).kw | m.ckw } else { 0 }) & !m.brief;
        // tokens that go at the end of turn, a land that is a creature this turn, a card that returns to hand
        if m.until.is_some() && !m.copy { return if m.until == Some(How::Bounce) { 1.7 } else { 0.0 } }
        if m.crewed && m.types & LAND != 0 {
            // --- blocks (made one by an effect that could have chosen another land: worth the attack that is still to come)
            let ready = !m.shapes.is_empty() && m.ctrl == self.active && !m.tapped && (!m.sick || k & HASTE != 0) && k & CANT_ATTACK == 0 && (self.attack_ahead() || self.phase == Phase::Combat && m.attacking.is_none() && !m.attacked);
            return if ready { (0.4 * m.p.max(0) as f32).min(4.0) } else { 0.0 }
        }
        // --- xyris and ivy (Hall of Echoes as a creature this turn, a legend too many while it lasts)
        if self.any.ivy && (m.echoing || self.spare_legend(i)) { return m.orig.filter(|_| m.echoing).map_or(0.0, |c| self.def(c).engine) + if self.attack_ahead() && m.ctrl == self.active && !m.tapped && !m.sick { 0.5 * m.p.max(0) as f32 } else { 0.0 } }
        // bonuses until end of turn are no lasting value
        let mut p = if k & TOUGH_HITS != 0 { (m.t - m.tt - m.tset[1]).max(0) as f32 } else { (m.p - m.tp - m.tset[0]).max(0) as f32 };
        if k & MUTE != 0 { p = 0.0 }
        // --- xyris and ivy (switched until end of turn)
        let tough = if m.twist { p = (m.t - m.tp - m.tset[0]).max(0) as f32; (m.p - m.tt - m.tset[1]).max(0) as f32 } else { (m.t - m.tt - m.tset[1]).max(0) as f32 };
        // a commander that kills by itself: 21 is enough
        if self.any.voltron && self.def(m.card).r.voltron {
            let cap = if k & DOUBLE != 0 { 11.0 } else { 21.0 };
            if p > cap { p = cap + 0.2 * (p - cap) }
        }
        let whole = p.max(0.5);
        // --- staples (it hits once)
        if k & DECAYED != 0 { return 0.45 * p + 0.1 }
        if k & CANT_ATTACK != 0 { p *= 0.4 }
        if k & INFECT != 0 { p *= 1.3 }
        if k & (PRO_CREATURES | SHADOW) != 0 { p *= 1.5 } else if k & FLYING != 0 { p *= 1.3 } else if k & (UNBLOCKABLE | ONLY_WALLS) != 0 { p *= 1.5 } else if k & (ISLANDWALK | THREE_BLOCKERS | NONBASICWALK | FEAR | SWAMPWALK | PLAINSWALK | MOUNTAINWALK | FORESTWALK | PASSES) != 0 { p *= 1.3 } else if k & (TRAMPLE | MENACE) != 0 { p *= 1.15 }
        if k & DOUBLE != 0 { p *= 1.6 } else if k & FIRST != 0 { p *= 1.1 }
        if k & LIFELINK != 0 { p *= 1.3 }
        if self.any.combat_times && m.p > 0 { p *= 1.0 + 0.6 * (self.combat_times(m.id, Some(m.owner)).max(self.combat_times(m.id, Some((m.owner + 1) % 4))) - 1) as f32 }
        let mut v = p + 0.4 * tough + if m.blank && !dulled { 0.0 } else { self.def(m.card).engine + if self.any.watches { self.fed(i) } else { 0.0 } };
        if k & DEATHTOUCH != 0 { v += 1.0 }
        if k & INDESTRUCTIBLE != 0 { v += 2.0 }
        if k & (HEXPROOF | SHROUD) != 0 { v += 0.8 }
        if k & VIGILANCE != 0 { v += 0.05 * p }
        if k & CANT_BLOCK != 0 { v -= 0.5 }
        // --- sephiroth (a shield counter saves it once, and modifies it)
        if self.any.cells && m.shields > 0 { v += 0.5 }
        if k & PRO_CREATURES != 0 { v += 1.0 }
        if m.aprot != 0 { v += self.guard_value(i, p) }
        if m.noted.is_some() { v += self.noted_spell(m) }
        // it can attack this turn
        let wakes = self.throttle && m.attacked || self.wakes() > 0 && self.more.contains(&Phase::Combat);
        if self.attack_ahead() && m.ctrl == self.active && (!m.tapped || wakes) && (!m.sick || k & HASTE != 0) { v += 0.3 * p + 0.5 * (m.tp + m.tset[0]) as f32 * p / whole }
        // goaded by somebody else: it fights for them
        if (m.goaded | m.urged) & !(1 << m.ctrl) != 0 && m.claims.is_empty() && !self.def(m.card).roams { v -= 0.35 * p + if k & FLYING == 0 { 0.5 * p } else { 0.0 } }
        if self.any.stay && m.tapped && self.stays_down(i) { v *= 0.4 }
        // --- blocks
        if k & CANT_UNTAP != 0 { v *= if m.tapped { 0.35 } else { 0.7 } }
        v.max(0.1)
    }
    /// Rounds that are left to profit, later ones counting less.
    pub(crate) fn left(&self) -> f32 {
        let r = (9.5 - self.turn as f32 / self.pl.len() as f32).max(1.5);
        (1.0 - 0.8f32.powf(r)) / 0.2
    }
    pub fn mana_of(&self, d: &Card) -> i32 {
        d.r.mana.iter().filter(|a| !a.sac && !a.abil_only).map(|a| if a.energy > 0 { 1 } else if a.fee > 0 || a.burst.is_some() || d.odd && a.n > 1 && a.cond.is_some() { 0 } else { a.n - (a.feed || a.filter.is_some()) as i32 }).max().unwrap_or(0)
    }
    // --- borg
    /// The same for a permanent: some make mana by their counters (mana only for the commander isn't counted).
    pub(crate) fn perm_mana(&self, m: &Perm) -> i32 {
        let d = self.def(m.orig.filter(|_| m.robot).unwrap_or(m.card));
        if !d.r.mana.iter().any(|a| a.per_charge) { return self.mana_of(d) }
        d.r.mana.iter().filter(|a| a.only.is_none() && !a.sac).map(|a| if a.per_charge { a.n * m.charge } else { a.n }).max().unwrap_or(0)
    }
    /// A Spacecraft on its way to its last threshold, and what it can do there.
    fn station_worth(&self, i: usize) -> f32 {
        let m = &self.bf[i];
        let d = self.def(m.card);
        let Some(s) = d.r.station.as_ref().filter(|_| !m.blank) else { return 0.0 };
        let fuel = d.r.mana.iter().any(|a| a.per_charge) && (self.pl[m.ctrl as usize].cmd_zone || self.held_lead(m.ctrl).is_some());
        let v = if fuel { 0.5 * m.charge.min(8) as f32 } else { 0.0 };
        if m.charge >= s.n { return v + s.worth }
        let body = if s.never_creature { 0.0 } else { 1.3 * d.p as f32 + 0.4 * d.t as f32 };
        v + 0.8 * (body + s.worth) * m.charge as f32 / s.n as f32
    }
    /// The mana of the permanent at i: an Aura can have taken it.
    pub(crate) fn mana_at(&self, i: usize) -> i32 {
        let n = self.mana_alone(i);
        // --- staples
        if self.any.pours && n > 0 { n + self.pours_at(i) } else { n }
    }
    pub(crate) fn mana_alone(&self, i: usize) -> i32 {
        let m = &self.bf[i];
        // --- xyris and ivy (Hall of Echoes: a land again after this turn)
        if m.echoing { return 1 }
        if m.gilded || m.stilled || self.law & STONY != 0 && m.types & ARTIFACT != 0 { return 0 }
        // --- staples
        if self.any.staples { if let Some(n) = self.odd_mana(i) { return n } }
        if self.any.alena && !m.blank {
            let r = &self.def(m.card).r;
            // what every land makes besides
            if r.tap_bonus.is_some() && r.tap_bonus_if.as_ref().map_or(true, |k| self.cond(k, &self.ctx(m.ctrl, self.view(i)))) { return self.lands(m.ctrl) }
            // Alena: not what she makes now. One mana, whatever comes later: the six-drops come before her (counted as three: -2.4 +- 1.3 points)
            if r.mana.first().is_some_and(|a| matches!(a.count, Some(Num::FreshPower))) { return 1 }
        }
        if let Some((a, k)) = self.def(m.card).r.mana.first().and_then(|a| Some((a, a.count.as_ref()?))) { return if m.blank { 0 } else { a.n * self.num(k, &self.ctx(m.ctrl, self.view(i))) } }
        if m.moon { return 1 }
        let n = self.perm_mana(m);
        // --- tally
        let n = if self.any.lends { n.max(self.lent_mana(i)) } else { n };
        let n = if self.any.land_mana || self.any.shigeki { self.mana_with(i, n) } else { n };
        // --- axonil
        let n = if self.lensed && n > 0 { n + self.lens_mana(i) } else { n };
        if self.any.fee || self.any.extra { self.land_mana_at(i, n) } else { n }
    }
    /// What a permanent's mana is worth to its controller, as `own` counts it.
    fn mana_value(&self, i: usize) -> f32 {
        let n = self.mana_at(i);
        if n == 0 { return 0.0 }
        let p = self.bf[i].ctrl;
        let all: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p).map(|i| self.mana_at(i)).sum();
        let v = |x: i32| (2.2 + 4.0 * (self.left() - 2.5).max(0.0)) * x.min(8) as f32 + 0.7 * (x - 8).max(0) as f32;
        v(all) - v(all - n)
    }
    /// The colours a mana ability gives p.
    pub fn makes(&self, p: u8, a: &ManaAb) -> u8 {
        match a.c.as_str() { "any" => self.deck(p).colors, "opp" | "own" | "lands" | "gates" | "among" | "devotion" => self.deck(p).colors, "fallen" => self.fallen_colors(p), c if c.contains('H') => self.deck(p).colors, c => mask_of(c) }
    }
    /// How much p's hand and commander gain from one more source of these colours.
    pub fn color_gain(&self, p: u8, mask: u8) -> f32 {
        let q = &self.pl[p as usize];
        let mut have = [0i32; 5];
        let mut mana = 1;
        for m in self.bf.iter().filter(|m| m.ctrl == p) {
            let d = self.def(m.card);
            mana += self.mana_of(d);
            let k = d.r.mana.iter().filter(|a| a.only.is_none() && !a.sac).fold(0, |k, a| k | self.makes(p, a));
            for c in 0..5 { have[c] += (k >> c & 1) as i32 }
        }
        let mut v = 0.0;
        for c in 0..5 { if mask & self.deck(p).colors & 1 << c != 0 { v += 0.2 / (1 + have[c]) as f32 } }
        for h in q.hand.iter().copied().chain(self.at_home(p).map(|x| x.1)) {
            let d = self.def(h);
            let lack = (0..5).filter(|&c| mask >> c & 1 == 1 && d.cost.c[c] as i32 > have[c]).count() as f32;
            v += lack / (1 + (d.mv - mana).abs()) as f32;
        }
        v
    }
    /// What losing a creature in combat costs.
    pub(crate) fn stake(&self, i: usize) -> f32 { self.stake_to(i, self.bf[i].ctrl) }
    /// The same for player q, who doesn't know what others hold.
    fn stake_to(&self, i: usize, q: u8) -> f32 {
        let p = self.bf[i].ctrl;
        self.creature_value(i) + self.mana_value(i) + if self.deck(p).combos.is_empty() { 0.0 } else { self.combo_stake(p, i, p != q) }
    }
    /// Reconfigured onto a creature: it can be a creature again for a little mana.
    fn can_unattach(&self, i: usize) -> bool {
        self.bf[i].attached != 0 && self.def(self.bf[i].card).r.equip.as_ref().map_or(false, |q| q.reconfigure.is_some())
    }
    pub fn perm_value(&self, i: usize) -> f32 {
        let d = self.def(self.bf[i].card);
        let mana = if d.types & LAND != 0 { 2.0 } else { 1.6 } * self.mana_at(i) as f32;
        if self.bf[i].moon { return mana }
        // --- staples (a land again after this turn)
        if self.any.arms && self.bf[i].echoing && self.bf[i].types & CREATURE == 0 { return mana }
        mana + self.station_worth(i) + if self.bf[i].types & CREATURE != 0 { self.creature_value(i) } else if self.can_unattach(i) { self.creature_value(i) - 1.5 } else if d.token || d.face { 1.0 } else { d.engine + self.loyalty(i) + if self.any.watches { self.fed(i) } else { 0.0 } }
    }
    fn loyalty(&self, i: usize) -> f32 {
        // --- names4
        if is_battle(self.bf[i].types) { return self.siege_worth(&self.bf[i], self.bf[i].charge) }
        if self.bf[i].types & PLANESWALKER != 0 { 0.4 * self.bf[i].charge as f32 } else { 0.0 }
    }
    /// What a card in hand is worth.
    pub(crate) fn hand_value(&self, p: u8, c: CardId, lands: i32, mana: i32) -> f32 {
        // (as in the command zone, and without the tax)
        if let Some(v) = self.lead_in_hand(p, c) { return 2.0 + v }
        let d = self.def(c);
        // less than any card that does something, more than a land too many
        if d.r.filler { return FILLER }
        // Anger: does its work from the graveyard
        if d.r.stat.iter().any(|s| s.zone == Zone::Graveyard) { return 0.6 }
        // --- vren (Dress Down: no more than the card it draws)
        if d.r.strips { return 0.6 }
        // --- moves
        if d.nags { return 0.1 }
        if d.back.is_some() && lands < 4 { return 2.0 }
        if d.types & LAND != 0 { return if lands < 5 { 2.0 } else if lands < 8 { 0.9 } else { 0.3 } + self.big_land(p, c) }
        if mana + 1 < d.mv && self.stashed(p, c) { return 0.3 }
        // waiting to be cast, worth more than another card but less than on the battlefield
        if self.sought(p) == Some(c) { return 3.0 }
        let late = (d.mv - mana - 2).max(0) as f32;
        // a cheap permanent is worth less in hand than on the battlefield, however small
        let full = if d.types & PERMANENT != 0 { (1.1 + 0.3 * d.mv as f32).min(2.0) } else { d.r.value.unwrap_or(2.0) * if self.deck(p).looper { 1.3 } else { 1.0 } };
        (full - 0.2 * late).max(0.8)
    }
    /// The most a card is worth in hand once combat is over: what mana is left now is lost at the end of the turn.
    fn no_reason_to_wait(&self, c: CardId, mana: i32) -> f32 {
        let d = self.def(c);
        // two cards for one, whatever the copy happens to draw
        if d.draws { return 1.4 }
        // its lands untap again: it costs nothing, and changes the two worst cards (which a trial can't see: it draws unknown cards)
        if d.types & (INSTANT | SORCERY) != 0 && d.r.spell.iter().any(|f| matches!(f, Fx::UntapLands { .. })) && d.r.spell.iter().any(|f| matches!(f, Fx::Draw { .. })) && self.lands(self.active) >= d.mv { return -0.2 }
        if !d.simple { return f32::MAX }
        // never more than on the battlefield
        let body = d.engine + if d.types & CREATURE != 0 { d.p as f32 + 0.4 * d.t as f32 } else { self.mana_of(d) as f32 * if mana < 8 { 2.2 } else { 0.7 } };
        (body - 0.1).max(0.3)
    }
    /// A big creature in a deck that brings them from its library: better there than in hand.
    pub fn stashed(&self, p: u8, c: CardId) -> bool {
        let (d, k) = (self.def(c), self.deck(p));
        k.stash > 0 && d.types & CREATURE != 0 && d.mv >= k.stash && !k.leads(c)
    }
    /// The card this player's searches are for, until it is on the battlefield.
    pub fn sought(&self, p: u8) -> Option<CardId> {
        // --- hermes (nothing big left in the library for a Polymorph: Mirrorform is the other way to win)
        if let Some(k) = self.deck(p).mirror { if !self.pl[p as usize].library.iter().any(|&c| self.stashed(p, c)) { return Some(k) } }
        self.deck(p).seek.filter(|&k| !self.bf.iter().any(|m| m.ctrl == p && m.card == k))
    }
    /// What a search adds to a card's own value: the sought card, or else another search that finds it.
    pub fn wished(&self, p: u8, c: CardId) -> f32 {
        let Some(k) = self.sought(p).filter(|k| !self.pl[p as usize].hand.contains(k)) else { return 0.0 };
        // not above everything: a rock that pays for it sooner may be better (always first: -0.4 +- 0.3 points for Hermes)
        if c == k { return 8.0 }
        let v = self.card_view(k, p);
        if self.def(c).r.spell.iter().any(|f| matches!(f, Fx::Tutor { f, gy: false, .. } if self.fits(f, &v, p, 0))) { 3.0 } else { 0.0 }
    }
    pub(crate) fn lands(&self, p: u8) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p && self.def(m.card).types & LAND != 0).count() as i32
    }
    /// How strong a player's position is, in units of about a mana's worth of board.
    pub fn own(&self, p: u8) -> f32 {
        let q = &self.pl[p as usize];
        if !q.alive { return 0.0 }
        let mut v = life_value(if self.any.voltron { self.life_left(p) } else { q.life });
        // no attack kills this player now: life counts half
        if self.any.gifts && v < life_value(40) && self.unlosing(p) { v = 0.5 * (v + life_value(40)) }
        if self.any.wear { v += self.shelters(p) }
        if !self.deck(p).combos.is_empty() { v += self.combo_value(p) }
        if self.any.shigeki { v += self.shigeki_value(p) }
        let (mut mana, mut lands) = (0, 0);
        // lands still to be fetched (Wayfarer's Bauble), Treasures and the like
        let (mut fetch, mut loose) = (0, 0);
        let (totem, rod) = (self.totem(), self.rodded(p));
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if self.side(i) != p { continue }
            let d = self.def(m.card);
            if !(totem && m.types & CREATURE != 0) && !(rod && m.types & ARTIFACT != 0) { mana += self.mana_at(i) }
            // --- borg
            if m.robot { lands += 1; continue }
            if m.linked != 0 {
                // it goes back in a turn or two
                if let Some(j) = self.idx(m.linked) { if self.bf[j].ctrl == p { v -= 0.6 * self.creature_value(j) } }
            }
            if d.r.station.is_some() { v += self.station_worth(i) }
            if !m.kept.is_empty() {
                let mut mv: Vec<i32> = m.kept.iter().map(|k| self.def(k.0)).filter(|k| k.types & CREATURE != 0).map(|k| k.mv).collect();
                mv.sort_by_key(|x| -x);
                v += mv.iter().take(3).map(|&x| 0.5 + 0.15 * x as f32).sum::<f32>();
            }
            if d.types & LAND != 0 || m.echoing { lands += 1 } else { fetch += d.fetches as i32 }
            v += if m.until.is_some() || m.moon { 0.0 } else if m.types & CREATURE != 0 { self.creature_value(i) } else if self.can_unattach(i) { self.creature_value(i) - 1.5 } else if d.token || d.face { if d.once { loose += 1; 0.0 } else { d.r.value.unwrap_or(1.0) } } else { d.engine + self.loyalty(i) + if self.any.watches { self.fed(i) } else { 0.0 } };
            if let Some(n) = d.r.toll.as_ref().filter(|_| !m.blank) {
                // life lost at the next upkeep; deadly is as good as lost
                let k = self.num(n, &self.ctx(p, self.view(i)));
                v -= life_value(q.life) - life_value(q.life - k) + if k >= q.life || k as usize >= q.library.len() { 30.0 } else { 0.0 };
            }
            v += 0.4 * m.charge.min(d.r.levels.max(4)) as f32 * (d.r.chapters.is_empty() && d.r.station.is_none() && m.types & PLANESWALKER == 0 && d.r.multikicker.is_none()) as u8 as f32;
            if m.hidden.is_some() { v += 1.5 }
        }
        // after combat: whatever isn't used now waits a whole round
        let spare = self.active == p && self.phase == Phase::Main2;
        // (a heap of Treasures is there to be spent)
        v += if spare { 0.8 * loose.min(2) as f32 + 0.35 * (loose - 2).max(0) as f32 } else { loose.min(8) as f32 + 0.3 * (loose - 8).max(0) as f32 };
        // mana early in the game pays every round
        let early = 4.0 * (self.left() - 2.5).max(0.0);
        let worth = |n: i32| (2.2 + early) * n.min(8) as f32 + 0.7 * (n - 8).max(0) as f32;
        v += worth(mana);
        if fetch > 0 { v += 0.6 * (worth(mana + fetch) - worth(mana)) }
        let mut seen = lands;
        for (k, &c) in q.hand.iter().enumerate() {
            let mut w = self.hand_value(p, c, seen, mana);
            if self.def(c).types & LAND != 0 { seen += 1 }
            if spare && !(self.astray && self.deck(p).leads(c)) { w = w.min(self.no_reason_to_wait(c, mana)) }
            // (with Yawgmoth the hand can grow without end: what is discarded in any case is worth next to nothing)
            v += if k < 7 { w } else if k > 8 && !self.copying && !self.deck(p).combos.is_empty() { 0.05 * w } else { 0.3 * w };
        }
        let there = std::cell::OnceCell::new();
        let pays = || *there.get_or_init(|| self.mana_available(p));
        for e in &q.exile {
            let d = self.def(e.card);
            // --- staples (one of them a turn: `court_value`)
            if self.any.leaders && e.by & !crate::game::GLEANED_BY == crate::game::GLEANED { continue }
            // --- named
            if e.by == crate::game::STASHED { v += 0.7 + self.hand_value(p, e.card, seen, mana); continue }
            let now = if d.types & LAND != 0 { q.land_drops > 0 } else { !d.copier && d.mv <= pays() };
            if e.free && d.types & LAND == 0 && self.active == p { v += 1.5 + 0.2 * d.mv as f32 } else if e.until > self.turn && !self.smoulders(e) { v += 1.3 } else if now && self.active == p { v += 1.2 }
        }
        if q.gy_cards {
            for &c in &q.gy { if self.def(c).r.stat.iter().any(|s| s.zone == Zone::Graveyard) { v += 2.0 } else if self.def(c).gy { v += 0.8 } }
        }
        // mana that is still there may pay for something; floating mana is about to be lost
        v += 0.25 * q.pool.iter().sum::<i32>().min(12) as f32 * (self.active == p) as u8 as f32;
        v += 0.25 * q.pool_spells.min(12) as f32 * (self.active == p) as u8 as f32;
        for &(c, n) in &q.suspended { v += 2.0 + 0.3 * self.def(c).mv as f32 - 0.3 * n as f32 }
        if q.emblem { v += 12.0 }
        // a counterspell or a protective instant with the mana for it
        // (with the colours too; a price of two of one colour is easily missed)
        if q.hand.iter().any(|&c| self.def(c).hold && self.def(c).mv <= pays() && (!self.any.gifts || self.can_pay(p, &self.def(c).cost, None, 0))) { v += 1.2 }
        // cards that can still be used from the graveyard
        if q.gy_cards {
            v += 0.8 * q.gy.iter().map(|&c| &self.def(c).r).filter(|r| r.flashback.is_some() || r.flashback_tap.is_some() || r.gy_cast.is_some() || r.disturb.is_some() || r.act.iter().any(|a| a.zone == Zone::Graveyard)).count() as f32;
        }
        if q.cmd_zone { v += 2.0 }
        if q.partner_zone { v += 2.0 }
        // --- sephiroth
        if self.any.cells { v += self.sephiroth_value(p) }
        // --- borg
        // a chosen card instead of a random one at the next draw
        if q.topped && q.known_top { if let Some(&c) = q.library.last() { v += (0.2 * self.def(c).mv as f32).min(1.2) } }
        v += self.upcoming(p);
        if self.monarch == Some(p) { v += 4.0 }
        // --- names4
        if self.any.named { v += self.dungeon_value(p) }
        // --- satya
        if q.energy > 0 || !self.extra_turns.is_empty() { v += self.energy_value(p) + 10.0 * self.extra_turns.iter().filter(|&&x| x == p).count() as f32 }
        // --- wort
        v += self.wort_value(p);
        // --- sidisi
        if self.any.short {
            // losing the race makes everything else worth less
            let r = self.race(p);
            v += if r < 0.0 { r / 100.0 * v.max(0.0) } else { r };
        }
        v += q.sought;
        for &c in &q.paradigm { v += 0.7 * self.def(c).r.value.unwrap_or(2.0) * self.left() }
        // --- brago
        v += self.flicker_worth(p);
        // --- hapatra
        if q.poison > 0 { v -= life_value(q.life) * (1.0 - (1.0 - 0.1 * q.poison.min(10) as f32).sqrt()) }
        v += self.minus_worth(p);
        // --- alexios
        if self.any.limits { v += self.worn_value(p) }
        // --- names3
        if self.any.prized { v += self.worn_prizes(p) }
        // --- lightpaws
        // --- shigeki
        // --- irenicus
        if self.any.gifts { v += self.gifts_value(p) }
        // --- loki
        // --- magar
        if self.any.notes { v += self.noted_worth(p) }
        // --- xyris
        if self.any.feast { v += self.feast(p) }
        // --- vren
        if self.any.vren { v += self.vren_value(p) }
        // (a wheel without a mana cost is there to be suspended)
        for &(c, _) in &q.suspended { if let (0, Some(Fx::WheelAll { .. })) = (self.def(c).mv, self.def(c).r.spell.first()) { v += self.def(c).r.value.unwrap_or(2.0) } }
        // --- vren (the best creature of a library, for nothing)
        for &(c, _) in &q.suspended { if let Some(Fx::Betray { .. }) = self.def(c).r.spell.first() { v += self.def(c).r.value.unwrap_or(2.0) } }
        // --- alena
        // --- kastral
        // --- blocks
        if self.any.bloom { v += self.bloom_value(p) }
        // --- lasting (what is only for a while)
        if self.any.lasting { v += self.pl[p as usize].rules.iter().map(|r| self.def(r.card).r.value.unwrap_or(0.3)).sum::<f32>() }
        // --- tally
        if self.any.tally { v += self.thrift_value(p) }
        // --- staples
        if self.any.staples { v += self.staples_value(p) }
        // --- named
        if self.any.named { v += self.named_value(p) }
        if self.any.watches { v += self.events_value(p) }
        if self.any.zones { v += self.zones_value(p) }
        if self.any.leaders { v += self.court_value(p) }
        // --- end
        v
    }
    // --- satya
    /// Energy in the bank: what it keeps on the battlefield at the end step first, then a rate that is higher with something
    /// big to spend it on, and falls once there is plenty.
    fn energy_value(&self, p: u8) -> f32 {
        let mut n = self.pl[p as usize].energy;
        let (mut v, mut rate) = (0.0, 0.4);
        for (i, m) in self.bf.iter().enumerate() {
            if m.ctrl != p { continue }
            let d = self.def(m.card);
            if m.ransom && d.mv <= n {
                n -= d.mv;
                v += self.perm_value(i);
            }
            if d.r.act.iter().any(|a| a.cost.e >= 6) { rate = 0.7 }
        }
        v + rate * n.min(8) as f32 + 0.6 * rate * (n - 8).clamp(0, 8) as f32 + 0.1 * (n - 16).max(0) as f32
    }
    /// Like `try_each`, but while attackers are declared each option is judged by how the attack goes, extra combats included.
    pub fn try_fight(&self, p: u8, n: usize, go: impl Fn(&mut Game, usize)) -> usize {
        if !self.before_blocks || self.active != p { return self.try_each(p, n, go) }
        // a probe of a huge board, or a board beyond all measure: the first option will do, else a turn takes seconds or hours
        if self.depth > 0 && self.bf.len() > BIG || self.bf.len() > MOB { return 0 }
        let att: Vec<(u32, u8)> = self.bf.iter().filter_map(|m| m.attacking.map(|q| (m.id, q))).collect();
        self.try_each(p, n, |g, k| {
            go(g, k);
            g.settle();
            if g.over { return }
            g.before_blocks = false;
            g.fight_on(None);
            while let Some(i) = g.bf.iter().position(|m| m.myriad) { g.leave(i, How::Exile) }
            for m in &mut g.bf { m.attacking = None }
            for _ in 0..3 {
                if g.extra_combat == 0 || g.over { break }
                g.extra_combat -= 1;
                let more = g.once_more(&att, self.next_id);
                if more.is_empty() { break }
                g.combat(&more);
            }
        })
    }
    /// On a copy: the next combat with the same attackers, and the creatures that have come since (`from`: the first of their numbers) with them, a copy of
    /// Lightning Runner that Satya made for example.
    fn once_more(&self, att: &[(u32, u8)], from: u32) -> Vec<(u32, u8)> {
        let ready = |id: u32| self.idx(id).is_some_and(|i| self.can_attack(&self.bf[i]));
        let mut v: Vec<(u32, u8)> = att.iter().filter(|(id, q)| self.pl[*q as usize].alive && ready(*id)).copied().collect();
        if let Some(&(_, q)) = v.first() { v.extend(self.bf.iter().filter(|m| m.id >= from && m.ctrl == self.active && m.p > 0 && !att.iter().any(|a| a.0 == m.id) && ready(m.id)).map(|m| (m.id, q))) }
        v
    }
    /// On a copy: up to n combats, one after the other for as long as there is another one, each with everything against the player with the least life.
    pub(crate) fn combats_on(&mut self, p: u8, n: i32) {
        for k in 0..n {
            if self.over || !self.pl[p as usize].alive || k >= AGAIN as i32 && self.bf.len() > MOB { return }
            let Some(q) = self.opps(p).into_iter().min_by_key(|&q| self.pl[q as usize].life) else { return };
            let att: Vec<(u32, u8)> = self.bf.iter().filter(|m| self.can_attack(m)).map(|m| (m.id, q)).collect();
            if att.is_empty() { return }
            self.combat(&att);
            if self.extra_combat == 0 { return }
            self.extra_combat -= 1;
        }
    }
    /// Energy paid for another combat (Lightning Runner): does it go on, each combat paying for the next, until that wins or takes more opponents
    /// out than this combat alone? (`try_fight` looks no further than the next one.)
    pub(crate) fn runs_on(&self, p: u8, pay: i32, then: &'static [Fx], c: &Ctx) -> bool {
        // (with a board beyond all measure it goes on once)
        if !self.before_blocks || self.active != p || self.bf.len() > MOB { return false }
        let without = { let mut g = self.trial(); g.fight_on(None); g.opps(p).len() };
        let mut g = self.trial();
        g.spend_energy(p, pay);
        g.chain = true;
        g.run(then, &mut Game::again(c));
        g.settle();
        if g.over { return g.pl[p as usize].alive }
        g.before_blocks = false;
        g.fight_on(None);
        g.end_combat();
        if g.extra_combat > 0 { g.extra_combat -= 1; g.combats_on(p, 25) }
        g.over && g.pl[p as usize].alive || g.pl[p as usize].alive && without > g.opps(p).len()
    }
    // --- wort
    // --- sidisi
    // --- brago
    // --- hapatra
    // --- alexios
    // --- lightpaws
    // --- shigeki
    // --- irenicus
    // --- loki
    // --- magar
    // --- xyris
    // --- alena
    // --- kastral
    // --- end
    /// How much each opponent's position counts against p (sums to 1).
    pub fn weights(&self, p: u8) -> [f32; 4] {
        let mut w = [0.0; 4];
        for q in self.opps(p) { w[q as usize] = self.own(q).max(1.0).powf(self.set.focus) }
        let s: f32 = w.iter().sum();
        if s > 0.0 { for x in &mut w { *x /= s } }
        w
    }
    pub fn can_block(&self, b: &Perm, a_kw: u64) -> bool {
        // --- events
        b.types & CREATURE != 0 && !b.tapped && a_kw & PRO_CREATURES == 0 && (a_kw ^ b.kw) & SHADOW == 0 && b.kw & CANT_BLOCK == 0 && a_kw & UNBLOCKABLE == 0 && !(a_kw & PROTECTION != 0 && self.def(b.card).colors != 0)
            && (a_kw & FLYING == 0 || b.kw & (FLYING | REACH) != 0) && !(a_kw & EVADE_SMALL != 0 && b.p <= 2) && !(a_kw & EVADE_BIG != 0 && b.p >= 2)
            && (a_kw & ONLY_WALLS == 0 || b.subs & self.db.wall != 0)
            && (a_kw & SCARES == 0 || b.subs & self.db.coward == 0)
            && (a_kw & FEAR == 0 || b.types & ARTIFACT != 0 || self.def(b.card).colors & 4 != 0)
            && (self.no_block.is_empty() || self.idx(b.id).map_or(true, |i| !self.no_block.iter().any(|f| self.fits_at(f, i, b.ctrl, 0))))
            && !(a_kw & NONBASICWALK != 0 && self.bf.iter().any(|m| m.ctrl == b.ctrl && m.types & LAND != 0 && m.types & BASIC == 0))
            && !(a_kw & ISLANDWALK != 0 && self.bf.iter().any(|m| m.ctrl == b.ctrl && m.types & LAND != 0 && m.subs & self.db.island != 0))
            // --- xyris and ivy
            && !(a_kw & (PLAINSWALK | MOUNTAINWALK | FORESTWALK) != 0 && self.walked(b.ctrl, a_kw))
            && !(a_kw & SWAMPWALK != 0 && self.bf.iter().any(|m| m.ctrl == b.ctrl && m.types & LAND != 0 && m.subs & self.db.swamp != 0))
    }
    /// What an attack of q with everything does to p past p's untapped creatures (and `again`, those that untap in time): damage, and unblocked creatures with deathtouch.
    pub(super) fn onslaught(&self, q: u8, p: u8, again: &[Perm]) -> (i32, i32) {
        let grass = (self.any.shigeki || self.any.arms) && self.has(p, |r| r.no_attack.is_some() || r.spellbound);
        let strength = self.strength(q);
        let mut att: Vec<(i32, u64)> = if self.any.limits { self.threats(q, p) } else { self.bf.iter()
            .filter(|m| m.ctrl == q && m.types & CREATURE != 0 && m.kw & CANT_ATTACK == 0 && m.p > 0 && m.until.is_none() && !(grass && self.kept_off(self.idx(m.id).unwrap(), p)) && !(m.goaded >> p & 1 == 1 && self.opps(q).len() > 1))
            .map(|m| (self.fells(p, m, hits_for(m) * strength * if m.kw & DOUBLE != 0 { 2 } else { 1 }), m.kw)).collect() };
        if self.any.wear { for a in &mut att { if a.1 & MUTE != 0 { a.0 = 0 } } }
        // --- xyris and ivy
        if self.any.feast {
            let n: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q).map(|i| self.soars(i, att.len() as i32)).sum();
            if n > 0 { for a in &mut att { a.0 += n } }
        }
        att.sort_by_key(|a| -a.0);
        let mut blk: Vec<&Perm> = self.bf.iter().filter(|m| m.ctrl == p && self.can_block(m, 0) && m.until.is_none() && !self.def(m.card).roams).collect();
        blk.extend(again);
        let (mut d, mut bites) = (0, 0);
        // --- vren
        let ring = if self.any.ring { self.bf.iter().find(|m| m.ring == Some(q)).map_or(0, |m| m.p) } else { 0 };
        for (pw, kw) in att {
            match blk.iter().position(|b| self.can_block(b, kw) && (kw & BEARER == 0 || b.p <= ring)) {
                Some(k) => {
                    let b = blk.remove(k);
                    if kw & TRAMPLE != 0 { d += (pw - b.t).max(0) }
                }
                None => { d += pw; if kw & BEARER != 0 && self.pl[q as usize].ring >= 4 { d += RING_LOSS } if kw & DEATHTOUCH != 0 { bites += 1 } }
            }
        }
        (d, bites)
    }
    /// What o's permanents can visibly do to q's life besides combat before q's next turn: abilities that deal damage, as often as there is mana, creatures to
    /// sacrifice or counters for them, triggers of o's upkeep, end step and attack, and once each what counts creatures that enter or die, spells and draws.
    fn sting(&self, o: u8, q: u8) -> i32 {
        let ahead = self.moves_before(o, q);
        let open = if o == self.active || !ahead { self.mana_available(o) } else { (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == o).map(|i| self.mana_at(i)).sum() };
        let hits = |fx: &[Fx], c: &Ctx, draws: bool| fx.iter().map(|f| match f {
            Fx::Damage { n, to: Sel::AnyTarget | Sel::Opps | Sel::Players, .. } | Fx::HitPlayer { n, .. } | Fx::LoseLife { n, who: Sel::Opps | Sel::Players } | Fx::Drain { n } | Fx::DrainOne { n } => self.num(n, c).max(0),
            Fx::Damage { n: n @ Num::Lit(_), to: Sel::ThatPlayer, .. } | Fx::LoseLife { n: n @ Num::Lit(_), who: Sel::ThatPlayer } if draws => self.num(n, c).max(0),
            _ => 0,
        }).map(|n| if self.any.burn { self.raised(&c.src, n) } else { n }).sum::<i32>();
        let (mut sum, mut paid) = (0, 0);
        for (i, m) in self.bf.iter().enumerate().filter(|(_, m)| m.ctrl == o && !m.blank) {
            let c = Ctx { that: q, x: m.x, ..self.ctx(o, self.view(i)) };
            for t in &self.def(m.card).r.trig {
                let n = match t.on {
                    Ev::Upkeep if !ahead || o == self.active => 0,
                    // --- axonil
                    Ev::AnyUpkeep if self.any.burn => 1,
                    Ev::Upkeep | Ev::End | Ev::Main if ahead => 1,
                    Ev::AttackSelf if ahead && o != self.active && m.kw & CANT_ATTACK == 0 => 1,
                    // (some creature will die or enter, somebody draws)
                    Ev::Die | Ev::Grave | Ev::Draw => 1,
                    Ev::Enter | Ev::Cast | Ev::Magecraft if ahead => 1,
                    _ => 0,
                };
                if n == 0 || t.pay.is_some() || matches!(t.on, Ev::Upkeep | Ev::End | Ev::Main) && t.cond.as_ref().is_some_and(|k| !self.cond(k, &c)) { continue }
                sum += hits(&t.fx, &c, matches!(t.on, Ev::Draw | Ev::AnyUpkeep));
            }
            // (without sacrifices: those are counted below)
            let fresh = if ahead && o != self.active { m.stun == 0 } else { self.fresh(m) };
            let best = self.acts(m).iter().filter(|a| a.zone == Zone::Battlefield && a.sac_f.is_none() && a.discard == 0 && a.pitch.is_none() && (!a.tap || fresh) && (ahead || !a.sorcery)).filter_map(|a| {
                let n = hits(&a.fx, &c, false);
                let k = self.act_cost(o, a, self.view(i), 0).mv();
                if n == 0 || k > open - paid || a.cost.e as i32 > self.pl[o as usize].energy || a.charge > m.charge { return None }
                let times = if a.tap || a.sac || a.once || k == 0 && a.charge == 0 && a.cost.e == 0 { 1 } else {
                    let mut t = i32::MAX;
                    if k > 0 { t = t.min((open - paid) / k) }
                    if a.charge > 0 { t = t.min(m.charge / a.charge) }
                    if a.cost.e > 0 { t = t.min(self.pl[o as usize].energy / a.cost.e as i32) }
                    t
                };
                Some((n * times, k * times))
            }).max();
            if let Some((n, k)) = best { sum += n; paid += k }
        }
        sum * self.strength(o) + self.outlets(o).1
    }
    /// Does o have (the rest of) a turn before q's next one?
    fn moves_before(&self, o: u8, q: u8) -> bool {
        let n = self.pl.len() as u8;
        let at = |x: u8| (x + n - self.active) % n;
        o == self.active || q == self.active || at(o) < at(q)
    }
    /// What q's life has to last for besides this combat until its next turn, as far as the table shows it: `sting` of everybody, and the attacks of those whose
    /// turns come first, past q's creatures.
    fn reserve_for(&self, q: u8) -> (i32, i32) {
        if self.shielded(q) || self.any.gifts && self.unlosing(q) { return (0, 0) }
        let opps = self.opps(q);
        (opps.iter().map(|&o| self.sting(o, q)).sum(), opps.iter().filter(|&&o| o != self.active && self.moves_before(o, q)).map(|&o| self.onslaught(o, q, &[]).0).sum())
    }
    /// The damage opponents could do before p's next turn, against p's untapped creatures.
    pub(crate) fn danger(&self, p: u8) -> f32 {
        if self.shielded(p) || self.any.gifts && self.unlosing(p) { return 0.0 }
        let life = self.pl[p as usize].life.max(1) as f32;
        let (mut total, mut worst) = (0.0f32, 0.0f32);
        // --- borg
        // what is tapped now but untaps before anyone attacks
        let mut again: Vec<Perm> = vec![];
        let ruled = if self.any.named { self.rulings_for(p) } else { vec![] };
        for (id, f) in self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| (m.id, m.card)).chain(ruled.into_iter().map(|k| (0, k))).filter_map(|(id, k)| self.def(k).r.untap_others.as_ref().map(|f| (id, f))) {
            for i in 0..self.bf.len() {
                let m = &self.bf[i];
                if m.ctrl != p || !m.tapped || m.stun > 0 || again.iter().any(|a| a.id == m.id) || !self.fits(f, &self.view(i), p, id) { continue }
                let mut m = m.clone();
                m.tapped = false;
                if self.can_block(&m, 0) { again.push(m) }
            }
        }
        for q in self.opps(p) {
            let (d, bites) = self.onslaught(q, p, &again);
            total += d as f32;
            worst = worst.max(d as f32);
            // (Fynn: two poison counters each)
            if bites > 0 && self.pl[p as usize].poison + 2 * bites >= 10 && self.has(q, |r| r.trig.iter().any(|t| t.on == Ev::Hit && matches!(t.fx.first(), Some(Fx::Poison { .. })))) { worst = worst.max(life) }
        }
        if self.any.wear {
            // Pariah: something else is hurt
            if let Some(i) = self.takes_for(p).and_then(|t| self.idx(t)) {
                let m = &self.bf[i];
                return if m.ctrl != p || m.kw & (INDESTRUCTIBLE | PRO_CREATURES) != 0 || worst < (m.t - m.dmg) as f32 { 0.0 } else { self.creature_value(i) };
            }
        }
        let r = (0.4 * total / life).min(1.5);
        8.0 * r * r.sqrt() + if worst >= life { 8.0 } else { 0.0 }
    }
    /// Creature cards that an opponent's deck may get back: the best four. A player's own don't count: that made Gisa
    /// careless with its creatures (-0.4 points over 30,000 paired games).
    pub fn graveyard(&self, p: u8) -> f32 {
        let back = self.deck(p).recursion;
        if back == 0.0 { return 0.0 }
        let mut mv: Vec<i32> = self.pl[p as usize].gy.iter().filter(|&&c| self.def(c).types & CREATURE != 0).map(|&c| self.def(c).mv).collect();
        mv.sort_by_key(|m| -m);
        back * mv.iter().take(4).map(|&m| 0.25 + 0.1 * m as f32).sum::<f32>()
    }
    /// The mana for an instant that takes every attacker is there: worth more the more an opponent could attack with. (For its owner only.)
    fn ambush(&self, p: u8) -> f32 {
        if !self.pl[p as usize].hand.iter().any(|&c| self.def(c).ambush && self.can_pay(p, &self.def(c).cost, None, 0)) { return 0.0 }
        let foe = self.opps(p).into_iter().map(|q| self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).map(|m| m.p.max(0)).sum::<i32>()).max().unwrap_or(0);
        (0.3 * foe as f32).min(8.0)
    }
    // ---- hands that nobody sees
    /// What n cards less in a hand of k are worth, for whoever doesn't know them: the worst go first (measured over whole games).
    pub(crate) fn blind_loss(n: usize, k: usize) -> f32 {
        // (what is more than seven cards is hardly worth anything)
        let extra = n.min(k.saturating_sub(7));
        let m = (n - extra) as f32;
        UNSEEN * m * (m / k.clamp(1, 7) as f32).powf(WORST) + SURPLUS * extra as f32
    }
    /// On a copy q discards. Which cards that are is up to the real hand, and whoever tries this can't see it: the difference to what anybody would expect is
    /// kept in `Player::masked`, and `score` leaves it out for all the others. q's own score has it as it is.
    pub(crate) fn unseen<R>(&mut self, q: u8, go: impl FnOnce(&mut Game) -> R) -> R {
        let k = self.pl[q as usize].hand.len();
        if self.depth == 0 || self.veiling || k == 0 { return go(self) }
        let worth = |g: &Game| g.own(q) + g.graveyard(q);
        let was = worth(self);
        self.veiling = true;
        let r = go(self);
        self.veiling = false;
        let n = k.saturating_sub(self.pl[q as usize].hand.len());
        if n > 0 {
            let more = worth(self) - was + Game::blind_loss(n, k);
            *self.pl[q as usize].masked.get_or_insert(0.0) += more;
        }
        r
    }
    /// The same for cards that move out of hands with `Fx::Move`. Who picks one from another hand picks the best (`pick_loss`), and whether there is one is unknown as well.
    pub(super) fn unseen_moves(&mut self, of: &[u8], pick: Option<&Filter>, me: u8, field: bool, mine: bool, go: impl FnOnce(&mut Game)) {
        let worth = |g: &Game, q: u8| g.own(q) + g.graveyard(q);
        let was: Vec<(usize, f32, f32, f32)> = of.iter().map(|&q| {
            let k = self.pl[q as usize].hand.len();
            (k, worth(self, q), pick.map_or(0.0, |f| self.pick_worth(q, f, k, me, false)), if field { pick.map_or(0.0, |f| self.pick_worth(q, f, k, me, true)) } else { 0.0 })
        }).collect();
        let (own, w) = (self.own(me), self.weights(me));
        self.veiling = true;
        go(self);
        self.veiling = false;
        if self.over { return }
        for (&q, (k, was, loss, gain)) in of.iter().zip(was) {
            if !self.pl[q as usize].alive { continue }
            let n = k.saturating_sub(self.pl[q as usize].hand.len());
            let loss = if pick.is_some() { loss } else { Game::blind_loss(n, k) };
            let more = worth(self, q) - was + loss - if mine { 0.0 } else { gain };
            *self.pl[q as usize].masked.get_or_insert(0.0) += more;
        }
        // (and what the card brings whoever took it: it goes in with the first of them)
        if let (true, Some(&q)) = (mine, of.first()) {
            let gain: f32 = if field { of.iter().map(|&q| self.pick_worth(q, pick.unwrap_or(&Filter::default()), self.pl[q as usize].hand.len() + 1, me, true)).sum() } else { 0.0 };
            *self.pl[q as usize].masked.get_or_insert(0.0) += (gain - (self.own(me) - own)) / w[q as usize].max(0.05);
        }
    }
    /// What the best matching one of k cards that nobody has seen is worth to q in hand (`field`: on the battlefield), as q's deck has them.
    fn pick_worth(&self, q: u8, f: &Filter, k: usize, me: u8, field: bool) -> f32 {
        let (lands, mana) = (self.lands(q), self.mana_available(q).max(self.lands(q)));
        let mut v: Vec<f32> = self.deck(q).cards.iter().filter(|&&c| self.fits(f, &self.card_view(c, q), me, u32::MAX)).map(|&c| if field { self.card_worth(c) } else { self.hand_value(q, c, lands, mana) }).collect();
        v.sort_by(|a, b| b.total_cmp(a));
        let n = self.deck(q).cards.len();
        let (mut none, mut sum) = (1.0, 0.0);
        for (i, v) in v.into_iter().enumerate() {
            // (none of the better ones is there, but this one)
            let next = none * n.saturating_sub(i + k) as f32 / (n - i) as f32;
            sum += (none - next) * v;
            none = next;
        }
        sum
    }
    /// The same for the card that q has just drawn after that: what it is worth depends on the rest of the hand.
    pub(crate) fn unseen_draw(&mut self, q: u8) {
        if self.depth == 0 || self.pl[q as usize].masked.is_none() { return }
        let with = self.own(q);
        let Some(c) = self.pl[q as usize].hand.pop() else { return };
        let more = with - self.own(q) - match self.pl[q as usize].hand.len() { n if n < 7 => FRESH + 0.045 * n as f32, _ => SURPLUS };
        let q = &mut self.pl[q as usize];
        q.hand.push(c);
        *q.masked.as_mut().unwrap() += more;
    }
    pub fn score(&self, p: u8, w: &[f32; 4]) -> f32 {
        if !self.pl[p as usize].alive { return -1e6 }
        if self.over { return 1e6 }
        // --- vren
        if self.any.vren { if let Some(g) = self.dressed() { return g.score(p, w) } }
        // --- axonil
        if self.any.burn { if let Some(v) = self.dusk(p, w) { return v } }
        let others: f32 = self.opps(p).iter().map(|&q| w[q as usize] * (self.own(q) + self.graveyard(q) - self.pl[q as usize].masked.unwrap_or(0.0))).sum();
        self.own(p) + if self.any.voltron { self.guard_worth(p) } else { 0.0 } + if self.any.aims { self.loot_ahead(p) } else { 0.0 } + self.ambush(p) - others - self.danger(p)
            // --- vren
            + if self.any.vren { self.silence_worth(p, w) } else { 0.0 }
            // --- axonil
            - if self.any.burn { self.embers(p) } else { 0.0 }
    }

    // ---- small choices inside effects
    pub fn worst_card(&self, p: u8) -> Option<usize> {
        let h = &self.pl[p as usize].hand;
        let (lands, mana) = (self.lands(p), self.mana_available(p).max(self.lands(p)));
        let held = h.iter().filter(|&&c| self.def(c).types & LAND != 0).count() as i32;
        // an Aura is two with a commander that searches for another one
        let two = |c: CardId| self.any.voltron && self.def(self.deck(p).commander).r.voltron && self.def(c).r.equip.as_ref().is_some_and(|q| q.aura.is_some());
        // a land that isn't there yet for most of the spells held: worth more than any one of them
        let short = if self.any.alena && 2 * h.iter().filter(|&&c| self.def(c).types & LAND == 0 && self.def(c).mv > mana + held - 1).count() > h.len() - held as usize { 1.5 } else { 0.0 };
        // basics that a permanent fetches again next turn (Land Tax): one for the land drop, the others are nothing
        let again = held > 1 && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Upkeep && matches!(t.fx.first(), Some(Fx::Search { f, to: To::Hand, .. }) if f.0.iter().any(|f| f.types & LAND != 0))
            // (the opponents play a land each before it looks)
            && match t.cond { None => true, Some(Cond::OppMoreLands) => self.opps(p).iter().any(|&q| self.lands(q) + 1 > self.lands(p)), _ => false }));
        let v = |c: CardId| if again && self.def(c).types & BASIC != 0 { 0.1 } else if self.def(c).types & LAND != 0 { self.hand_value(p, c, lands + held - 1, mana) + short } else { self.hand_value(p, c, lands, mana) + 0.01 * self.def(c).mv as f32 + two(c) as i32 as f32 };
        // (what comes back from the graveyard as a creature is discarded sooner)
        let v = |c: CardId| self.lead_in_hand(p, c).unwrap_or_else(|| v(c) - if self.any.notes { self.better_dead(p, c) } else { 0.0 });
        if !self.deck(p).combos.is_empty() { return (0..h.len()).map(|k| (k, v(h[k]) + if self.lead_in_hand(p, h[k]).is_some() { 0.0 } else { self.combo_keep(p, h[k]) })).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0) }
        (0..h.len()).min_by(|&a, &b| v(h[a]).total_cmp(&v(h[b])))
    }
    /// Is discarding the worst card to draw `draw` good?
    pub fn wants_rummage(&self, p: u8, draw: i32) -> bool {
        let Some(k) = self.worst_card(p) else { return false };
        if self.pl[p as usize].library.len() < 8 { return false }
        let mana = self.mana_available(p).max(self.lands(p));
        let c = self.pl[p as usize].hand[k];
        self.lead_in_hand(p, c).unwrap_or_else(|| self.hand_value(p, c, self.lands(p), mana)) < 1.4 * draw as f32
    }
    /// How much p wants this card in hand now, the lands held counted.
    pub fn want(&self, p: u8, c: CardId) -> f32 {
        if let Some(v) = self.lead_in_hand(p, c) { return v }
        let held = self.pl[p as usize].hand.iter().filter(|&&c| self.def(c).types & LAND != 0).count() as i32;
        let (lands, d) = (self.lands(p), self.def(c));
        let mana = self.mana_available(p).max(lands);
        self.hand_value(p, c, lands + if d.types & LAND != 0 { 2 * held } else { 0 }, mana) + if d.types & LAND == 0 { 0.03 * d.mv.min(mana + 2) as f32 } else { 0.0 }
    }
    pub fn targetable(&self, i: usize, by: u8) -> bool {
        self.targetable_as(i, by, self.src_of)
    }
    /// The same for a source of these colours and types.
    pub fn targetable_as(&self, i: usize, by: u8, src: Option<(u8, u8)>) -> bool { self.targetable_by(i, by, src, self.by_spell) }
    /// ... and as said, for a spell or an ability.
    pub(crate) fn targetable_by(&self, i: usize, by: u8, src: Option<(u8, u8)>, spell: bool) -> bool {
        if self.no_aim { return true }
        // --- named5
        if self.any.named && self.out_of_reach(i, by) { return false }
        // --- staples
        if self.any.watches && self.bf[i].ctrl != by && !self.bf[i].blank && self.def(self.bf[i].card).r.ward_blight > 0 && !self.bf.iter().any(|m| m.ctrl == by && m.types & CREATURE != 0) { return false }
        if self.any.leaders && self.bf[i].ctrl != by && !self.bf[i].blank && !self.unwarded(i) && self.def(self.bf[i].card).r.ward_sac.as_ref().is_some_and(|f| self.victims(by, f).len() < self.def(self.bf[i].card).r.ward_sacs.max(1) as usize) { return false }
        // --- late
        if self.any.late && self.bf[i].ctrl != by && src.is_some_and(|(k, t)| self.hidden_from(i, k, t)) { return false }
        self.bf[i].kw & SHROUD == 0 && !(self.bf[i].kw & HEXPROOF_MONO != 0 && self.bf[i].ctrl != by && src.is_some_and(|(k, _)| (k & 31).count_ones() == 1)) && !(self.bf[i].kw & HEXPROOF_ABILITIES != 0 && src.is_some() && !spell && self.bf[i].ctrl != by) && src.map_or(true, |(k, t)| !self.guarded(i, k, t) && (self.bf[i].ctrl == by || self.bf[i].tshun & k == 0)) && (self.bf[i].ctrl == by || (self.def(self.bf[i].card).r.ward_poison == 0 || self.pl[by as usize].poison + self.def(self.bf[i].card).r.ward_poison < 10) && (self.def(self.bf[i].card).r.ward_discard as usize <= self.pl[by as usize].hand.len() || self.unwarded(i)) && self.bf[i].kw & (if self.any.guile && self.pierces(by) { PROTECTION } else { HEXPROOF | PROTECTION }) == 0
            && self.ward_of(i).map_or(true, |w| self.can_pay(by, &w, None, 0) || self.ward_bends(i, by, &w))
            && (!self.any.birds || self.aim_tax_ok(i, by, spell)))
    }
    pub fn pick_damage_target(&self, to: &Sel, n: i32, dt: bool, c: &Ctx) -> Option<Target> {
        if let (Some((p, q)), Sel::AnyTarget) = (self.volley_at, to) { if p == c.ctrl { return Some(Target::Player(q)) } }
        if let Some(t) = self.force { return if t & PLAYER != 0 { Some(Target::Player((t & !PLAYER) as u8)) } else { self.idx(t).map(Target::Perm) } }
        let w = self.weights(c.ctrl);
        let n = if self.any.vex && n > 0 { n + self.vexed(c.ctrl) } else { n };
        let n = n * if self.any.double || self.pl[c.ctrl as usize].times > 1 { self.times(&c.src, u8::MAX) } else { 1 };
        // --- axonil
        let burn = if self.any.burn { self.raised(&c.src, n) } else { n };
        let mut best: Option<(f32, Target)> = None;
        let mut offer = |v: f32, t: Target| if best.as_ref().map_or(true, |b| v > b.0) { best = Some((v, t)) };
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if !self.unwanted(i, c.ctrl) || m.types & (CREATURE | PLANESWALKER) == 0 || c.used.contains(&m.id) || !self.targetable(i, c.ctrl) || m.tprot & c.src.colors != 0 { continue }
            // --- names4 (a Siege says "any other target")
            if m.id == c.src.id && is_battle(m.types) { continue }
            let ok = match to {
                Sel::AnyTarget => true,
                Sel::Target(f) => self.fits_at(f, i, c.ctrl, c.src.id),
                Sel::Defending(f) => m.ctrl == c.that && self.fits_at(f, i, c.ctrl, c.src.id),
                _ => false,
            };
            if !ok { continue }
            let dies = if m.types & CREATURE == 0 { n >= m.charge } else { m.kw & INDESTRUCTIBLE == 0 && (dt || m.dmg + n >= m.t) && !m.deathtouched && m.dmg < m.t };
            // (one that fights for us now only dies or is left alone)
            if !dies && m.ctrl == c.ctrl { continue }
            // the threat it is to us counts on top of what its owner loses
            offer(if dies { self.riddance(i, c.ctrl, &w) } else { 0.0 }, Target::Perm(i));
        }
        if matches!(to, Sel::AnyTarget) {
            for q in self.opps(c.ctrl) {
                if c.used.contains(&(PLAYER | q as u32)) { continue }
                if !self.open_to(q, c.ctrl) { continue }
                let l = self.pl[q as usize].life;
                let v = if burn >= l { w[q as usize] * self.own(q) } else { w[q as usize] * (life_value(l) - life_value(l - burn)) };
                offer(v + 0.01, Target::Player(q));
            }
        }
        best.map(|b| b.1)
    }
    pub fn pick_removal_target(&self, to: &Sel, how: How, c: &Ctx) -> Option<usize> {
        // (a given target has to be of the right kind; whose it is, is the pilot's own rule: a spell can be turned on its caster)
        if let Some(t) = self.force { return self.idx(t).filter(|&i| match to { Sel::Target(f) => (0..self.pl.len() as u8).any(|q| self.fits_at(f, i, q, c.src.id)), _ => true }) }
        let theirs = self.pick_threat(to, how, c);
        // its own Abyssal Persecutor, when opponents live only by it
        let Sel::Target(f) = to else { return theirs };
        let own = self.last_mercy(c.ctrl).filter(|&i| self.takes_own(f, i, how, c));
        match (own, theirs) { (Some(i), Some(j)) if i != j && !self.mercy_first(c.ctrl, i, j, how) => theirs, (Some(_), _) => own, _ => theirs }
    }
    /// The same without its own Persecutor.
    fn pick_threat(&self, to: &Sel, how: How, c: &Ctx) -> Option<usize> {
        let w = self.weights(c.ctrl);
        let (Sel::Target(f) | Sel::Defending(f)) = to else { return None };
        let me = c.ctrl;
        let mercy = self.last_mercy(me);
        // ("a creature you control": one of these it has to be, the one that is missed least)
        let own_only = matches!(to, Sel::Target(_)) && f.0.iter().all(|f| f.who == Who::You);
        let acid = self.bf.iter().any(|a| a.ctrl == me && self.def(a.card).r.equip.as_ref().is_some_and(|q| q.doom)) || !self.doomed.is_empty();
        let v = |i: usize| {
            let m = &self.bf[i];
            let mut v = self.riddance(i, me, &w);
            // cards it holds come back
            for &(k, q) in &m.exiled { let x = self.card_worth(k); v += if q == me { x } else { -(w[q as usize] + 0.15) * x } }
            // it goes in any case (Reality Acid)
            if acid && self.acid_on(i, me) { v *= 0.05 }
            // (within a loop without end)
            if how != How::ExileUntil { v += self.in_turn(i, me).unwrap_or(0.0) }
            // (Grasp of Fate there: what never comes back, then the best cards to hold)
            if how == How::ExileUntil && self.no_end == Some(me) && self.stays_away(i) { v += 1000.0 }
            v
        };
        let may = |i: usize| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id) && (!matches!(to, Sel::Defending(_)) || self.bf[i].ctrl == c.that)
            && !(how == How::Destroy && self.bf[i].kw & INDESTRUCTIBLE != 0)
            && !c.used.contains(&self.bf[i].id) && self.bf[i].tprot & c.src.colors == 0 && (own_only || self.unwanted(i, me) && mercy != Some(i))
            && !self.dear(i, me) && if how == How::ExileUntil { self.no_end != Some(me) || !self.acid_on(i, me) && (self.armed(i, me) >= 0.0 || !self.work_left(me)) } else { self.in_turn(i, me).is_some() }
            // (Grasp of Fate only holds a card until the next round: it isn't worth much life)
            && !(how == How::ExileUntil && self.copying && !self.is_human(me) && self.bite(i, me) > 0 && self.pl[me as usize].life - self.owing - self.bite(i, me) < 20);
        let best = (0..self.bf.len()).filter(|&i| may(i))
            .map(|i| (i, v(i)))
            .max_by(|a, b| a.1.total_cmp(&b.1));
        // about to die: rather what prevents that
        if self.depth < 2 && self.no_end != Some(me) && self.danger(me) >= 8.0 && best.is_some() {
            let mut all: Vec<(usize, f32)> = (0..self.bf.len()).filter(|&i| (self.bf[i].types & CREATURE != 0 || self.any.feast && self.soars(i, 6) > 0) && self.bf[i].ctrl != me && may(i)).map(|i| (i, v(i))).collect();
            all.sort_by(|a, b| b.1.total_cmp(&a.1));
            let safe = |i: usize| { let mut g = self.shallow(); g.bf.remove(i); g.refresh(); g.danger(me) < 8.0 };
            if let Some(x) = all.iter().take(5).find(|x| safe(x.0)) { return Some(x.0) }
        }
        if acid && how == How::Bounce && !self.copying {
            // its own Reality Acid back to hand: what it enchants is sacrificed
            let own = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].owner == me && self.def(self.bf[i].card).r.equip.as_ref().is_some_and(|q| q.doom) && self.targetable(i, me) && self.fits_at(f, i, me, c.src.id))
                .filter_map(|i| { let j = self.idx(self.bf[i].attached).filter(|&j| self.bf[j].ctrl != me && !self.doomed.contains(&self.bf[j].id))?; Some((i, (w[self.bf[j].ctrl as usize] + 0.15) * self.perm_value(j) + 1.5)) })
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some(o) = own { if best.is_none_or(|b| o.1 > b.1) { return Some(o.0) } }
        }
        best.map(|x| x.0)
    }
    /// Player p's own Aura will see it sacrificed, or it is about to be.
    pub(crate) fn acid_on(&self, i: usize, p: u8) -> bool {
        let id = self.bf[i].id;
        self.sacrificable(i) && (self.doomed.contains(&id) || self.bf.iter().any(|a| a.attached == id && a.ctrl == p && self.def(a.card).r.equip.as_ref().is_some_and(|q| q.doom)))
    }
    /// `used`: bits of modes that can't be chosen again.
    pub fn pick_mode(&self, of: &'static [Vec<Fx>], used: u32, c: &Ctx) -> Option<usize> {
        let free = |k: &usize| used >> k & 1 == 0;
        // (dozens of triggers with a choice are waiting: no trials within trials)
        if self.depth >= 3 || self.tired() || self.depth > 0 && self.triggers_waiting() > 24 || self.crowded() { return (0..of.len()).find(free) }
        let w = self.weights(c.ctrl);
        // (a loop's triggers come in hundreds: an estimate will do within a trial)
        if self.copying && self.depth > 0 {
            let v = |k: usize| self.fx_worth(c.ctrl, c.src.id, &of[k], &w);
            return (0..of.len()).filter(free).max_by(|&a, &b| v(a).total_cmp(&v(b)).then(b.cmp(&a)));
        }
        // haste for a turn is worth what the attack brings
        let hasty = |f: &Fx| matches!(f, Fx::Pump { kw, .. } if kw.0 & HASTE != 0);
        let attack = self.depth < 2 && !self.playout && self.active == c.ctrl && self.phase != Phase::Combat && self.attack_ahead() && of.iter().flatten().any(hasty);
        let v = |k: usize| {
            let mut g = self.probe();
            let mut c2 = Ctx { ctrl: c.ctrl, src: c.src, it: c.it, that: c.that, x: c.x, n: c.n, used: vec![], counting: false };
            g.run(&of[k], &mut c2);
            g.settle();
            if attack && !g.over { g.attack_now() }
            g.score(c.ctrl, &w)
        };
        let s: Vec<(usize, f32)> = (0..of.len()).filter(free).map(|k| (k, v(k))).collect();
        s.into_iter().fold(None, |b: Option<(usize, f32)>, k| match b { Some(j) if j.1 >= k.1 => Some(j), _ => Some(k) }).map(|x| x.0)
    }
    /// Cursed Mirror: the creature whose copy does most this turn (what it leaves behind, plus an attack), if any.
    /// Not our own legends: one of the two would go.
    pub fn pick_copy(&self, p: u8, mirror: CardId) -> Option<CardId> {
        let mut kinds: Vec<(f32, CardId)> = vec![];
        for i in 0..self.bf.len() {
            let (m, d) = (&self.bf[i], self.def(self.bf[i].card));
            // (--- named: one that keeps its own name stands beside it)
            let ours = d.legendary && !self.def(mirror).r.own_name && self.bf.iter().any(|o| o.ctrl == p && o.card == m.card);
            if d.types & CREATURE == 0 || ours || kinds.iter().any(|k| k.1 == m.card) { continue }
            kinds.push((self.creature_value(i), m.card));
        }
        kinds.sort_by(|a, b| b.0.total_cmp(&a.0));
        if self.depth >= 2 || self.tired() { return kinds.first().filter(|k| self.def(k.1).t > 0).map(|k| k.1) }
        let w = self.weights(p);
        let base = self.score(p, &w);
        kinds.iter().take(6).filter(|k| self.def(k.1).t > 0).map(|&(_, c)| {
            let mut g = self.probe();
            let id = g.enter_copy(mirror, c, p);
            g.settle();
            // it is a creature for this turn only
            let body = g.idx(id).map_or(0.0, |i| 0.75 * g.creature_value(i));
            (g.score(p, &w) - base - body, c)
        }).filter(|x| x.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }
    /// Cast this for free, or keep it? (a sweeper can hurt)
    pub fn wants_free(&self, p: u8, card: CardId) -> bool { self.free_gain(p, card) > 0.0 }
    /// What p gains by casting it for free (a permanent: enough).
    pub(crate) fn free_gain(&self, p: u8, card: CardId) -> f32 {
        let d = self.def(card);
        if d.types & PERMANENT != 0 || self.depth >= 3 || self.tired() { return if d.cost.x == 0 { 1.0 } else { -1.0 } }
        let w = self.weights(p);
        let mut g = self.probe();
        let mut c = g.ctx(p, g.card_view(card, p));
        g.run(&d.r.spell, &mut c);
        g.settle();
        g.score(p, &w) - self.score(p, &w)
    }
    /// Would the spell resolving cost q enough?
    pub fn wants_counter(&self, q: u8, p: u8, card: CardId, x: i32) -> bool {
        // the last chance: a combo that isn't stopped wins the game, whatever this spell does by itself
        if (self.in_combo || self.in_loop) && self.active == p && q != p { return true }
        let w = self.weights(q);
        // --- staples
        if self.any.zones && self.about_to_win(p, card) { return true }
        let mut g = self.probe();
        g.pl[p as usize].unread = true;
        g.resolve_spell_inner(p, card, x, false);
        g.settle();
        // --- staples (what the card in hand is worth that it costs)
        let dear = if self.any.staples { self.dear_answer(q, p, card, x) } else { 0.0 };
        // --- axonil (what the lands do to q that pay for it)
        let price = if self.barbed > 0 { self.answer_toll(q, p, card, x) } else { 0.0 };
        // --- named (what it brings q as its own)
        let gain = if self.any.named { self.commandeer_gain(q, p, card, x, &w) } else { 0.0 };
        self.score(q, &w) - g.score(q, &w) + gain > 2.0 + price + dear
    }
    /// Auras that help go on our best creature, the others on the best one of an opponent.
    pub fn pick_aura_target(&self, p: u8, q: &Equip, id: u32) -> Option<usize> {
        if let Some(i) = self.pick_land_aura(p, q, id) { return i }
        // --- staples
        if self.any.zones && q.any && q.mine { if let Some(i) = self.other_bearer(p, q, id) { return Some(i) } }
        if q.doom {
            return (0..self.bf.len()).filter(|&i| self.side(i) != p && self.targetable(i, p) && self.fits(q.aura.as_ref().unwrap(), &self.view(i), p, id) && !self.is_doomed(i))
                .map(|i| (i, (self.weights(p)[self.side(i) as usize] + 0.15) * self.perm_value(i) + if self.no_end == Some(p) { self.armed(i, p) - if self.bf[i].types & LAND != 0 { 100.0 } else { 0.0 } - if self.costly_end(i, p) { 250.0 } else { 0.0 } }
                        // (as the loop starts it isn't known yet to be without end, but with little life left the first victims count already)
                        else if self.copying && self.costly_end(i, p) && !self.is_human(p) && self.pl[p as usize].life < 20 { -250.0 } else { 0.0 }
                    // (what can't be sacrificed gains nothing; nor what would take the last life)
                    - if !self.sacrificable(i) { 1000.0 } else if self.dear(i, p) { 2000.0 } else { 0.0 })).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        }
        // --- xyris and ivy (control of it)
        if q.takes {
            let w = self.weights(p);
            return (0..self.bf.len()).filter(|&i| self.worth_keeping(i, p) && self.targetable(i, p) && self.fits(q.aura.as_ref().unwrap(), &self.view(i), p, id))
                .map(|i| (i, (1.0 + w[self.side(i) as usize]) * self.perm_value(i))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        }
        // (for artifacts: the best one, creature or not)
        if q.any && q.aura.as_ref().is_some_and(|f| f.0.iter().all(|f| f.types & ARTIFACT != 0 && f.types & CREATURE == 0)) {
            let (w, own) = (self.weights(p), !q.harm);
            return (0..self.bf.len()).filter(|&i| self.bf[i].id != id && (self.side(i) == p) == own && self.wearable(q, i, p) && self.targetable(i, p))
                .map(|i| (i, self.perm_value(i) * if own { 1.0 } else { w[self.side(i) as usize] + 0.15 })).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        }
        if self.any.wear { return self.aura_target(p, q, id) }
        let help = q.mine || q.kw.0 != 0 || !matches!(q.p, Num::Lit(n) if n <= 0);
        let w = self.weights(p);
        if q.moon {
            // what it leaves is a land for {C}
            return (0..self.bf.len()).filter(|&i| self.side(i) != p && self.targetable(i, p) && self.fits(q.aura.as_ref().unwrap(), &self.view(i), p, id))
                .map(|i| (i, (w[self.side(i) as usize] + 0.15) * (self.perm_value(i) - 2.0))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        }
        // a new body instead of the old one (Kenrith's Transformation): theirs gets worse, or ours better
        let body = q.base.filter(|_| q.blank).map(|b| b[0] as f32 + 0.4 * b[1] as f32);
        if let Some(b) = body {
            return (0..self.bf.len()).filter(|&i| self.bf[i].types & CREATURE != 0 && self.targetable(i, p) && self.fits(q.aura.as_ref().unwrap(), &self.view(i), p, id))
                .map(|i| { let less = self.creature_value(i) - b; (i, if self.side(i) == p { -less } else { (w[self.side(i) as usize] + 0.15) * less }) })
                .max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        }
        (0..self.bf.len()).filter(|&i| {
            let m = &self.bf[i];
            m.types & CREATURE != 0 && (self.side(i) == p) == help && self.targetable(i, p) && self.fits(q.aura.as_ref().unwrap(), &self.view(i), p, id)
        }).map(|i| (i, self.creature_value(i) * if help { 1.0 } else { w[self.side(i) as usize] + 0.15 }))
            .max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    }

    pub(crate) fn tired(&self) -> bool { self.depth > 0 && TRIALS.with(|t| t.get()) >= TRIAL_LIMIT }
    /// A storm turn or dozens of triggers waiting: no trials within trials, nor within playouts.
    fn crowded(&self) -> bool { (self.depth > 0 || self.playout) && (self.bf.len() > 90 || self.stack.len() > 25) }
    /// A choice made as something resolves: each option on a copy, the best position wins (ties: the first).
    #[track_caller]
    pub fn try_each(&self, p: u8, n: usize, go: impl Fn(&mut Game, usize)) -> usize { self.try_each_at(p, n, go, std::panic::Location::caller()) }
    pub(crate) fn try_each_at(&self, p: u8, n: usize, go: impl Fn(&mut Game, usize), place: &std::panic::Location) -> usize {
        if n < 2 || self.depth >= 3 || self.tired() || self.crowded() { return 0 }
        let w = self.weights(p);
        let mut best = (f32::MIN, 0);
        let second = self.asks_second(p);
        let mut all: Vec<f32> = vec![];
        for k in 0..n {
            let mut g = self.probe();
            g.no_crowd();
            go(&mut g, k);
            g.settle();
            let v = g.score(p, &w);
            if v > best.0 + 0.01 { best = (v, k) }
            if second { all.push(v) }
        }
        if second { return self.second_choice(p, &all, best.1, place, &go) }
        best.1
    }

    // --- borg
    /// Can b block a (evasion, and protection from b's colours)?
    pub fn may_block(&self, b: &Perm, a: &Perm) -> bool {
        let k = self.def(b.card).colors;
        self.can_block(b, a.kw) && a.tprot & k == 0 && (a.aprot | a.tprot) & if k == 0 { 32 } else { k } == 0 && a.tshun & k == 0 && !self.shuns(a, b) && !self.too_big(b, a) && !(self.any.slips && self.slips(a, b))
            // --- named
            && a.past >> (b.ctrl & 7) & 1 == 0 && !(a.brisk && b.kw & HASTE == 0)
    }
    /// Pay life instead of discarding?
    pub fn rather_life(&self, p: u8, n: i32) -> bool {
        let l = self.pl[p as usize].life;
        let Some(k) = self.worst_card(p) else { return true };
        if l <= n { return false }
        let mana = self.mana_available(p).max(self.lands(p));
        life_value(l) - life_value(l - n) < self.hand_value(p, self.pl[p as usize].hand[k], self.lands(p), mana)
    }
    /// The worst card in hand, and the worst that matches.
    pub fn discard_options(&self, p: u8, f: &Filter) -> Vec<usize> {
        let mut out: Vec<usize> = self.worst_card(p).into_iter().collect();
        let h = &self.pl[p as usize].hand;
        let mana = self.mana_available(p).max(self.lands(p));
        let v = |k: usize| self.hand_value(p, h[k], self.lands(p), mana) + 0.01 * self.def(h[k]).mv as f32;
        let m = (0..h.len()).filter(|&k| self.fits(f, &self.card_view(h[k], p), p, 0)).min_by(|&a, &b| v(a).total_cmp(&v(b)));
        if let Some(k) = m { if !out.contains(&k) { out.push(k) } }
        out
    }
    /// Artifacts of p that do something with charge counters.
    pub fn charge_targets(&self, p: u8) -> Vec<u32> {
        let uses = |r: &Rules| r.station.is_some() || r.charges.is_some() || r.mana.iter().any(|a| a.per_charge)
            || r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Charge { .. }))) || r.act.iter().any(|a| a.charge > 0);
        let mut v: Vec<(bool, i32, u32)> = self.bf.iter().filter(|m| m.ctrl == p && m.types & ARTIFACT != 0 && uses(&self.def(m.card).r))
            .map(|m| (self.def(m.card).r.mana.is_empty(), -m.charge, m.id)).collect();
        v.sort();
        v.truncate(6);
        v.into_iter().map(|x| x.2).collect()
    }
    /// How many copies of the spell just cast to pay for: against what else the mana could buy.
    pub fn pick_replicas(&self, p: u8, cost: &Cost, card: CardId, x: i32) -> i32 {
        if self.depth >= 3 || self.tired() { return 0 }
        let later = |c: CardId| {
            let d = self.def(c);
            if d.types & (LAND | INSTANT | SORCERY) != 0 || d.cost.x > 0 { 0.0 } else { 0.8 * d.mv as f32 }
        };
        let w = self.weights(p);
        let mut best = (f32::MIN, 0);
        for k in 0..=4 {
            let mut all = *cost;
            for c in &mut all.c { *c *= k }
            all.g *= k;
            if k > 0 && !self.can_pay(p, &all, None, 0) { break }
            let mut g = self.probe();
            g.replicate(p, cost, k as i32, card, x);
            // the spell itself resolves after its copies
            g.enter(card, p, p, x, false, false, None);
            g.settle();
            let v = g.score(p, &w) + if self.active == p { g.still_buys(p, &later) } else { 0.0 };
            if v > best.0 + EPS { best = (v, k as i32) }
        }
        best.1
    }
    /// Spacecraft of p that are short of their last threshold.
    fn crafts(&self, p: u8) -> Vec<(u32, u8)> {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.station.as_ref().map_or(false, |s| m.charge < s.n))
            .map(|m| (m.id, self.def(m.card).r.act.iter().position(|a| a.station).unwrap() as u8)).collect()
    }
    /// Different creatures that could be tapped for this Spacecraft: those that can't attack first, then the weakest.
    fn crew_of(&self, p: u8, craft: u32) -> Vec<(bool, i32, CardId, u32)> {
        let mut v: Vec<(bool, i32, CardId, u32)> = self.bf.iter().filter(|m| m.ctrl == p && m.id != craft && !m.tapped && m.types & CREATURE != 0 && m.p > 0)
            .map(|m| (self.can_attack(m), m.p, m.card, m.id)).collect();
        v.sort();
        v
    }
    fn is_station(&self, a: &Action) -> bool {
        matches!(a, Action::Ability(id, k, _) if self.idx(*id).map_or(false, |i| self.def(self.bf[i].card).r.act.get(*k as usize).map_or(false, |a| a.station)))
    }
    /// After combat on a copy: taps what is better tapped for a Spacecraft.
    fn station_rest(&mut self, p: u8) {
        if self.over || !self.pl[p as usize].alive { return }
        let w = self.weights(p);
        let mut now = self.score(p, &w);
        for (id, k) in self.crafts(p) {
            for (_, _, _, t) in self.crew_of(p, id).into_iter().rev() {
                if !self.crafts(p).iter().any(|c| c.0 == id) { break }
                // --- late (Suppression Field: it costs mana)
                if self.any.tally && !self.legal(p, Action::Ability(id, k, t as i32)) { break }
                let mut g = self.probe();
                g.act(p, Action::Ability(id, k, t as i32));
                let v = g.score(p, &w);
                if v > now + EPS {
                    self.act(p, Action::Ability(id, k, t as i32));
                    now = v;
                }
            }
        }
    }
    /// Before combat: creatures that do more by tapping for a Spacecraft now than by attacking. Everything that stays home
    /// anyway waits for the second main phase.
    fn station_first(&self, p: u8) -> Option<Vec<Action>> {
        if self.phase != Phase::Main1 || self.playout { return None }
        let crafts = self.crafts(p);
        if crafts.is_empty() || !self.bf.iter().any(|m| self.can_attack(m) && m.p > 0) { return None }
        let w = self.weights(p);
        let mut plans: Vec<Vec<Action>> = vec![vec![]];
        for (id, k) in crafts {
            let m = &self.bf[self.idx(id).unwrap()];
            let need = self.def(m.card).r.station.as_ref().unwrap().n - m.charge;
            let crew = self.crew_of(p, id);
            let to = |t: u32| Action::Ability(id, k, t as i32);
            // enough for the threshold, or everyone
            let (mut got, mut all) = (0, vec![]);
            for c in &crew { if got < need { got += c.1; all.push(to(c.3)) } }
            // one attacker: the strongest, the weakest
            let one = crew.iter().filter(|c| c.0).map(|c| vec![to(c.3)]);
            let one: Vec<_> = one.collect();
            for x in [Some(all), one.first().cloned(), one.last().cloned()].into_iter().flatten() { if !x.is_empty() && !plans.contains(&x) { plans.push(x) } }
        }
        plans.truncate(8);
        let v: Vec<f32> = plans.iter().map(|x| {
            let mut g = self.probe();
            for &a in x { if g.legal(p, a) { g.act(p, a) } }
            g.attack_now();
            g.station_rest(p);
            g.score(p, &w)
        }).collect();
        let k = (1..plans.len()).max_by(|&a, &b| v[a].total_cmp(&v[b]))?;
        (v[k] > v[0] + EPS).then(|| plans.swap_remove(k))
    }

    // ---- main phase
    /// Lands: a tapped one unless an untapped one casts something now; coloured ones until there are three.
    pub fn pick_land(&self, p: u8) -> Option<From> {
        let q = &self.pl[p as usize];
        if q.land_drops <= 0 { return None }
        let mut opts: Vec<(From, CardId)> = q.hand.iter().enumerate().map(|(i, &c)| (From::Hand(i), c)).collect();
        opts.extend(q.exile.iter().enumerate().filter(|(_, e)| e.until >= self.turn).map(|(i, e)| (From::Exile(i), e.card)));
        // --- blocks
        if let (true, Some(&c)) = (self.any.bloom && self.from_the_top(p), q.library.last()) { opts.push((From::Top, c)) }
        // --- staples
        if self.any.zones {
            let land = |c: CardId| self.def(c).types & LAND != 0 || self.def(c).back.is_some();
            opts.extend((0..q.gy.len()).filter(|&k| land(q.gy[k]) && self.land_way(p, q.gy[k], From::Gy(k)).is_some()).map(|k| (From::Gy(k), q.gy[k])));
            if let Some(&c) = q.library.last().filter(|&&c| self.top_known(p) && land(c) && self.land_way(p, c, From::Top).is_some()) { if !opts.iter().any(|x| x.0 == From::Top) { opts.push((From::Top, c)) } }
        }
        // one that returns a land as it enters has only itself while there is no other: for later
        if self.lands(p) == 0 { opts.retain(|(_, c)| !self.def(*c).r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(|f| matches!(f, Fx::ReturnLand)))) }
        // a spell with a land on its back only while lands are short and there is no other
        let real = opts.iter().any(|(_, c)| self.def(*c).types & LAND != 0);
        opts.retain(|(_, c)| self.def(*c).types & LAND != 0 || (!real && self.def(*c).back.is_some() && self.lands(p) < 5));
        if self.any.shigeki && !self.in_danger(p) { opts.retain(|(_, c)| !self.def(*c).r.refuge) }
        if opts.is_empty() { return None }
        let mana = self.mana_available(p);
        let mut spells: Vec<(From, CardId)> = q.hand.iter().enumerate().map(|(i, &c)| (From::Hand(i), c)).filter(|(_, c)| self.def(*c).types & LAND == 0).collect();
        spells.extend(self.at_home(p));
        // what each land lets p cast this turn, colours and all
        let mut seen: Vec<(CardId, f32)> = vec![];
        let look = self.depth == 0 && opts.iter().any(|x| x.1 != opts[0].1) && spells.iter().any(|&(f, c)| self.spell_cost(p, c, f, self.def(c).plain_x()).mv() > 0);
        if look {
            for &(f, c) in &opts {
                if seen.iter().any(|x| x.0 == c) { continue }
                let mut g = self.probe();
                g.act(p, Action::Land(f));
                g.settle();
                let can = g.castable(p);
                seen.push((c, g.still_buys(p, &|c| if can.contains(&c) { self.def(c).mv as f32 } else { 0.0 })));
            }
        }
        let need = if look {
            let can = self.castable(p);
            let now = self.still_buys(p, &|c| if can.contains(&c) { self.def(c).mv as f32 } else { 0.0 });
            seen.iter().any(|x| x.1 > now + EPS)
        } else { spells.iter().any(|&(f, c)| self.spell_cost(p, c, f, self.def(c).plain_x()).mv() == mana + 1) };
        let many = self.deck(p).colors.count_ones() > 1;
        let colored = self.bf.iter().filter(|m| m.ctrl == p && self.def(m.card).r.mana.iter().any(|a| a.c != "C")).count();
        let lands = self.lands(p);
        // (it isn't held back for want of another land: any other one will do)
        let bog = if opts.len() > 1 && opts.iter().any(|x| self.is_bog(x.1)) { self.bog_worth(p) } else { None };
        let v = |f: &From, c: CardId| -> f32 {
            let d = self.def(c);
            let col = d.r.mana.iter().any(|a| a.c != "C" && a.only.is_none());
            let mut v = 0.0;
            // --- named5
            if self.dear_land(p, c) { v -= 30.0 }
            if d.r.tapped { v += if need { -3.0 } else { 3.0 } }
            // one that would enter tapped now
            if !d.r.land_later && d.r.tapped_unless.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(p, self.card_view(c, p)))) { v += if need { -3.0 } else { 1.5 } }
            // (whatever else it does: a turn without the spell costs more)
            if self.any.alena && d.r.tapped && need { v -= 6.0 }
            // it does something if it enters untapped: later, when it can
            if let (Some(k), true) = (&d.r.tapped_unless, d.r.land_later) { v += if self.cond(k, &self.ctx(p, self.card_view(c, p))) { 1.0 } else { -4.0 } }
            if many {
                let mask = d.r.mana.iter().filter(|a| a.only.is_none()).fold(0, |k, a| k | self.makes(p, a));
                v += 4.0 * self.color_gain(p, mask).min(2.0);
            } else if col { v += if colored < 3 { 5.0 } else { 0.0 } } else { v += 1.0 }
            if self.mana_of(d) > 1 { v += if lands >= 4 { 4.0 } else { -8.0 } }
            if q.fees { v += self.land_order(p, c) }
            if matches!(f, From::Exile(_)) { v += 10.0 }
            // --- staples (what lies in the graveyard first: the hand keeps its lands)
            if matches!(f, From::Gy(_)) { v += 2.5 }
            // (and what lies on top makes room for the next card)
            if self.any.zones && matches!(f, From::Top) { v += 3.5 }
            if d.r.refuge { v += 30.0 }
            if d.r.barren { v -= if need || lands < 4 { 20.0 } else { 6.0 } }
            if let Some(b) = bog.filter(|_| self.is_bog(c)) { v += if b > 0.5 { b.min(4.0) } else { -6.0 } }
            if self.deck(p).looper && d.types & BASIC != 0 { v += 6.0 }
            v
        };
        if look {
            // (a mana of that is worth more than anything else about a land)
            let v = |f: &From, c: CardId| v(f, c) + 4.0 * seen.iter().find(|x| x.0 == c).map_or(0.0, |x| x.1);
            return opts.into_iter().max_by(|a, b| v(&a.0, a.1).total_cmp(&v(&b.0, b.1))).map(|o| o.0);
        }
        opts.into_iter().max_by(|a, b| v(&a.0, a.1).total_cmp(&v(&b.0, b.1))).map(|o| o.0)
    }
    pub fn actions(&self, p: u8, instant: bool) -> Vec<Action> {
        let mut v = self.actions_of(p, instant, self.is_human(p));
        // (62 copies of one Sphinx, each with every X: 766 trials for each play)
        if self.bf.len() > HEAP && !self.is_human(p) { self.one_of_each(&mut v) }
        // --- staples
        if self.any.staples && !self.is_human(p) { v.retain(|&a| !self.idles(p, a)) }
        // --- names3 (all abilities gone until end of turn, and nothing else: only in a fight of its own)
        if self.any.named && !self.is_human(p) && !(self.phase == Phase::Combat && (self.active == p || self.bf.iter().any(|m| m.attacking == Some(p)))) {
            v.retain(|&a| !matches!(a, Action::Cast(f, x) if self.from_card(p, f).is_some_and(|c| { let s = &self.def(c).r.spree; !s.is_empty() && s.iter().enumerate().filter(|(k, _)| x >> k & 1 == 1).all(|(_, m)| m.fx.iter().all(|f| matches!(f, Fx::StripAll { .. }))) })))
        }
        // --- names3 (The Chain Veil without a planeswalker only costs life)
        if self.any.named && !self.is_human(p) && !self.bf.iter().any(|m| m.ctrl == p && m.types & PLANESWALKER != 0) { v.retain(|&a| !a.cast().and_then(|(f, _)| self.from_card(p, f)).is_some_and(|c| self.def(c).r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::VeilMore))))) }
        if self.any.zones && !self.is_human(p) { v.retain(|&a| !self.zones_waits(p, a)) }
        if self.any.leaders && !self.is_human(p) { self.court_picks(p, instant, &mut v) }
        if !self.is_human(p) { self.no_idle_gift(p, &mut v); self.sash_stays_free(p, &mut v) }
        v
    }
    /// Perch Protection with the gift hides everything for a round and hands an opponent a turn: only for somebody in danger (or as an
    /// answer, `perch_answer`). A position looks safe while everything is phased out, so Monte Carlo liked it with 41 life and nobody near.
    pub(crate) fn no_idle_gift(&self, p: u8, v: &mut Vec<Action>) {
        if !self.any.birds { return }
        let gift = |a: &Action| matches!(*a, Action::Cast(f, 1) if self.from_card(p, f).is_some_and(|c| self.def(c).r.spell.iter().any(|x| matches!(x, Fx::Perch))));
        if v.iter().any(gift) && !(self.active != p && self.phase == Phase::Combat) && self.danger(p) < 8.0 { v.retain(|a| !gift(a)) }
    }
    /// Of permanents that are the same in everything only the first one's abilities, and only the first one as a target for Equipment.
    fn one_of_each(&self, v: &mut Vec<Action>) {
        let like = |id: u32| self.idx(id).map_or(id, |i| {
            let m = &self.bf[i];
            let bare = |m: &Perm| m.attached == 0 && m.exiled.is_empty() && !self.bf.iter().any(|a| a.attached == m.id);
            let same = |a: &Perm| (a.card, a.ctrl, a.owner, a.copy, a.p, a.t, a.kw, a.types) == (m.card, m.ctrl, m.owner, m.copy, m.p, m.t, m.kw, m.types)
                && (a.tapped, a.sick, a.dmg, a.blank, a.until, a.attacking) == (m.tapped, m.sick, m.dmg, m.blank, m.until, m.attacking) && a.counters == m.counters && a.charge == m.charge;
            if !bare(m) { return id }
            self.bf[..i].iter().find(|a| same(a) && bare(a)).map_or(id, |a| a.id)
        });
        // (the first that is listed: another one may have been used already)
        let mut seen = std::collections::HashSet::new();
        v.retain(|&a| match a { Action::Ability(id, k, x) => seen.insert((like(id), k as u32, x)), Action::Equip(e, t) => seen.insert((like(e), u32::MAX, like(t) as i32)), _ => true });
        // of an X paid with energy only the least and the greatest (`actions_of` lists them in order)
        let ex = |id: u32, k: u8| self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| a.cost.ex && !matches!(a.fx.first(), Some(Fx::RaiseX { .. })));
        let all = v.clone();
        let next = |i: usize, id: u32, k: u8| matches!(all.get(i), Some(&Action::Ability(j, l, _)) if (j, l) == (id, k));
        let mut i = 0;
        v.retain(|&a| { i += 1; match a { Action::Ability(id, k, x) => x == 1 || !next(i, id, k) || !ex(id, k), _ => true } });
    }
    /// What p can do now. `full`: everything for a person, not only what is worth a pilot's trial.
    pub fn actions_of(&self, p: u8, instant: bool, full: bool) -> Vec<Action> {
        // --- permits
        const MOST: i32 = 20;
        let kind = |id: u32| { let m = &self.bf[self.idx(id).unwrap()]; (m.card, m.p, if full { (m.t, m.tapped, m.sick && m.types & CREATURE != 0, m.counters, m.charge, m.dmg, self.bf.iter().any(|a| a.attached == id).then_some(id)) } else { Default::default() }) };
        let q = &self.pl[p as usize];
        let mut out: Vec<Action> = vec![];
        let watch = self.any.aims && self.watches(p);
        // --- xyris and ivy (Ivy's player, and every person once an Ivy is there, chooses a spell's one target as it is cast)
        let (first, cheaper) = (self.aims_first(p, full), self.any.ivy && self.cheaper_aims());
        let mut seen: Vec<CardId> = vec![];
        let mut from: Vec<(From, CardId)> = q.hand.iter().enumerate().map(|(i, &c)| (From::Hand(i), c)).collect();
        from.extend(self.at_home(p));
        from.extend(q.exile.iter().enumerate().filter(|(_, e)| e.until >= self.turn).map(|(i, e)| (From::Exile(i), e.card)));
        if let Some(&top) = q.library.last() {
            if self.bf.iter().any(|m| m.ctrl == p && self.def(m.card).r.cast_top.as_ref().map_or(false, |f| self.fits(f, &self.card_view(top, p), p, 0))) || self.any.bloom && self.from_the_top(p) || self.any.zones && !self.roads(p, top, From::Top, None).is_empty() {
                from.push((From::Top, top));
            }
        }
        if q.gy_cards || !q.jump.is_empty() || !q.flashy.is_empty() || self.any.zones || self.any.named { from.extend((0..q.gy.len()).map(|i| (From::Gy(i), q.gy[i])).filter(|&(f, _)| self.from_card(p, f).is_some())) }
        // --- named3
        if self.any.named { out.extend([From::Cmd, From::Partner].map(|f| Action::Cast(f, crate::game::SUMMON)).into_iter().filter(|&a| self.legal(p, a))) }
        for (f, c) in from {
            let d = self.def(c);
            // --- late
            let cheaper = cheaper || !d.r.aim_less.is_empty();
            // --- sets (a land with an adventure: its other half is a spell)
            if d.types & LAND != 0 && d.half.is_none() || seen.contains(&c) { continue }
            // --- named3 (the other half is an instant)
            if instant && self.any.named && d.omen.is_some_and(|o| self.def(o).types & INSTANT != 0 && self.def(o).cost.x == 0) && self.legal(p, Action::Cast(f, OMEN + 1)) { seen.push(c); out.push(Action::Cast(f, OMEN + 1)) }
            if instant && d.types & INSTANT == 0 && d.kw & FLASH == 0 && !d.r.flash_if.as_ref().is_some_and(|k| self.cond(k, &self.ctx(p, self.card_view(c, p)))) && d.half.is_none() && !q.flash && !self.late_flash(p) && !self.flashes_by(p, c) && /* --- named5 */ !d.r.offering
                && !self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.give_flash.as_ref().map_or(false, |g| self.fits(g, &self.card_view(c, p), p, 0))) { continue }
            if let Some(h) = d.half.filter(|&h| !instant || self.def(h).types & INSTANT != 0) {
                if self.legal(p, Action::Cast(f, HALF)) {
                    match if first { self.ivy_options(p, h, 0, instant, full) } else { None } {
                        Some(v) => out.extend(v.into_iter().map(|t| Action::At(f, HALF, t)).filter(|&a| self.legal(p, a))),
                        None => out.push(Action::Cast(f, HALF)),
                    }
                }
            }
            if d.types & LAND != 0 { seen.push(c); continue }
            if instant && d.half.is_some() && d.types & INSTANT == 0 && !(self.any.vren && (q.flash || self.late_flash(p) || self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.give_flash.as_ref().is_some_and(|g| self.fits(g, &self.card_view(c, p), p, 0))))) { continue }
            if d.r.spell.iter().any(|x| matches!(x, Fx::Counter { .. })) && d.r.counter_or.is_none() && d.r.or_modes.is_empty() || d.copier && !(full && d.types & CREATURE != 0) { continue }
            // --- xyris and ivy (only in answer to an ability)
            if d.r.quash && d.types & CREATURE == 0 { continue }
            seen.push(c);
            if !self.time_for(p, c, instant) { continue }
            let mut xs = vec![1];
            if d.cost.x > 0 {
                let m = self.max_x(p, c, f);
                // (unkicked, for what triggers on a cast)
                let zero = d.r.zero_x || d.r.multikicker.is_some() && (full || d.types & CREATURE != 0) || d.r.multikicker.is_some() && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Cast));
                if m < 1 && !zero { continue }
                xs = if d.types & CREATURE != 0 && !full { vec![if m > 1 && self.any.staples && self.banned(p, c, None, m) { m - 1 } else { m }] } else { (1 - zero as i32..=m.min(if full { MOST } else { 8 })).collect() };
                if d.r.big_x || full && m > MOST { self.more_x(p, m, &mut xs) }
            } else if d.r.life_x {
                // only what kills something more
                xs = self.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| m.t).filter(|&t| t > 0 && t < q.life).collect();
                // (nothing lives through more than the greatest toughness)
                if full { xs = (1..=xs.iter().copied().max().unwrap_or(0).min(MOST)).collect() }
                xs.sort();
                xs.dedup();
            // --- named3 (what is worth next to nothing)
            } else if let Some(f) = &d.r.sac_less {
                let of = self.many(p, f, 0);
                let n = of.len() as i32;
                let k = of.iter().filter_map(|&x| self.idx(x)).filter(|&i| self.perm_value(i) + self.kin_loss(i) < 1.0).count() as i32;
                xs = if full { (0..=n).collect() } else if k > 0 { vec![0, k] } else { vec![0] };
            // --- named5
            } else if d.r.blight_x {
                let n = self.tallest(p);
                xs = if full { (0..=n).collect() } else { [1, 2, 3, 4, 6, 8, n].into_iter().filter(|&k| k > 0 && k <= n).collect() };
                xs.dedup();
            } else if d.r.sac_x {
                let n = self.givable(p).len() as i32;
                xs = [0, 1, 2, 3, 4, 6, 9, 14, n].into_iter().filter(|&k| k <= n).collect();
                xs.dedup();
                if full { xs = (0..=n).collect() }
            } else if d.r.kicker.is_some() || d.r.alt.is_some() || d.r.other.is_some() {
                xs = vec![0, 1];
            } else if !d.r.spree.is_empty() {
                xs = (1..1 << d.r.spree.len()).collect();
            } else if let Some(k) = &d.r.sac_cost {
                xs = vec![];
                let mut kinds = vec![];
                for id in self.victims(p, k) {
                    if (full || kinds.len() < 8) && !kinds.contains(&kind(id)) { kinds.push(kind(id)); xs.push(id as i32) }
                }
            } else if !d.r.or_modes.is_empty() {
                xs = (1..=d.r.or_modes.len() as i32).collect();
            } else if !d.r.pick_one.is_empty() {
                xs = (1..=d.r.pick_one.len() as i32).collect();
                if d.r.or_discard { xs.push(0) }
            } else if d.r.modes > 1 && (full || self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).count() >= 4) {
                xs = (1..=d.r.modes).collect();
            } else if d.r.chapters.len() > 1 && !d.r.in_order {
                xs = (1..=d.r.chapters.len() as i32).collect();
            }
            // --- named5 (at instant speed only by offering)
            if d.r.offering && instant && d.kw & FLASH == 0 && !self.flashes_by(p, c) && !self.late_flash(p) && !q.flash { xs.retain(|&x| x == 1) }
            for x in xs {
                let a = Action::Cast(f, x);
                if !self.legal(p, a) && !(first && cheaper) { continue }
                match if watch && !(first && !self.seizes(p)) { self.aim_options(p, c, x, instant, full) } else if first { self.ivy_options(p, c, x, instant, full) } else { None } {
                    // (up to one target: without any it is cast all the same)
                    Some(v) if v.is_empty() && self.aims_none(c, x) => if self.legal(p, a) { out.push(a) },
                    Some(v) => {
                        out.extend(v.into_iter().map(|t| Action::At(f, x, t)).filter(|&a| self.legal(p, a)));
                        if full && self.any.ivy && self.aims_none(c, x) && self.legal(p, a) { out.push(a) }
                    }
                    None if first && cheaper && !self.legal(p, a) => {}
                    None => {
                        out.push(a);
                        // --- blocks
                        if self.any.kids && d.types & CREATURE != 0 { let b = Action::Cast(f, crate::game::KID - x); if self.legal(p, b) { out.push(b) } }
                    }
                }
            }
            // --- staples
            if self.any.leaders { let a = Action::Cast(f, crate::game::OFFERED); if self.legal(p, a) { out.push(a) } }
            if d.r.mutate.is_some() { out.extend(self.mutate_options(p, c, full).into_iter().map(|t| Action::At(f, MUTATE, t)).filter(|&a| self.legal(p, a))) }
            // --- named3 (an instant; and without X there is one way)
            if let Some(o) = d.omen.filter(|_| !instant) { out.extend((1..=if self.any.named && self.def(o).cost.x == 0 { 1 } else if full { MOST } else { 8 }).map(|x| Action::Cast(f, OMEN + x)).filter(|&a| self.legal(p, a))) }
        }
        let mut best: Vec<(f32, u32)> = vec![];
        for (i, m) in self.bf.iter().enumerate() {
            // --- named3 (what any player may activate)
            if m.ctrl != p && !(self.any.named && !m.blank && self.def(m.card).r.act.iter().any(|a| a.anyone)) { continue }
            let d = self.def(m.card);
            // equal copies of a permanent with borrowed abilities: one of them will do
            if d.r.top_acts && self.bf[..i].iter().any(|o| o.ctrl == p && o.card == m.card && self.fresh(o) == self.fresh(m)) { continue }
            for (k, a) in self.acts(m).iter().enumerate() {
                if m.ctrl != p && !a.anyone { continue }
                let useful = match a.fx.first() { Some(Fx::PlayHidden) => m.hidden.is_some(), Some(Fx::FromVoid) => full || !instant, Some(Fx::CopySpell { .. } | Fx::CopyTrigger | Fx::CopyUncast | Fx::Counter { .. }) => false,
                    // a token for one turn: rather at the last end step, so that it stays for this player's turn
                    Some(Fx::Mirror) => full || !self.end_step || self.opps(self.active).first() == Some(&p),
                    // a shield: for a fight, or in answer to removal
                    Some(Fx::Regenerate { .. }) => full || !self.fights.is_empty(),
                    // --- staples (mana for nothing but what is cast right after it)
                    Some(Fx::AddMix { .. } | Fx::AddFor { .. }) => full || self.phase != Phase::Combat && self.active == p,
                    // (what it costs is paid as the mana is needed: `ManaAb::wanes`)
                    _ if a.wither > 0 && self.def(m.card).r.mana.iter().any(|a| a.wanes) => full,
                    // --- names4
                    Some(Fx::Cube) => full || self.cube_helps(p, m.id),
                    Some(Fx::NextImprovise) => full || self.tinkers(p, m.id),
                    // --- named (in answer to something, `escape`)
                    _ if a.discard > 0 && Game::steps_out(a) => full,
                    // (a copy for this turn: while there is something to do with it)
                    Some(Fx::EchoGrave | Fx::EchoMine { .. }) => full || self.active == p && self.phase != Phase::Combat, _ => true };
                // (a person may use what is meant for combat at any time; not what costs nothing and then does nothing)
                if (a.combat || a.before && !self.opens_way(p, i, a, instant)) && !(full && (a.sac || a.tap || a.cost.mv() > 0 || a.sac_f.is_some() || a.tap_f.is_some() || a.discard > 0 || a.pitch.is_some() || a.life > 0)) || !useful || (instant && a.sorcery && !(a.loyalty.is_some() && self.any.named && self.has(p, |r| r.loyal_fast))) { continue }
                // --- xyris and ivy
                if self.any.feast && !full && self.wheel_waits(p, &a.fx) { continue }
                let mut xs = vec![0];
                if a.cost.x > 0 { xs = (0..=if full { MOST } else { 8 }).collect() }
                if a.cost.ex { xs = (/* --- named5 */ !full as i32..=q.energy.min(if full { 60 } else { 12 })).collect() }
                // --- vren
                if let Some(f) = &a.sac_many { xs = (1..=(self.many(p, f, m.id).len() as i32).min(if full { MOST } else { 8 })).collect() }
                if a.discard_x { xs = (1..=q.hand.len() as i32).collect() }
                if a.charge_x { xs = counters_to_pay(1, m.charge) }
                // --- tally
                if a.loyalty_x { xs = counters_to_pay(0, m.charge) }
                // --- named5 (as many counters as there are)
                if let Some(n) = self.marks_for(p, a, m.id) { xs = counters_to_pay(1, n) }
                if a.some_x { xs.retain(|&x| x > 0) }
                if let Some(f) = a.sac_f.as_ref().filter(|f| matches!(f.n, Num::Lit(1)) && !a.cost.ex) {
                    // each different creature that could be sacrificed, up to six
                    let mut kinds = vec![];
                    xs = vec![];
                    for id in self.fodder_of(p, a, f, m.id) {
                        // --- named (a commander for one mana)
                        if !full && a.tap && matches!(a.fx[..], [Fx::AddAny { n: Num::Lit(1) }]) && self.idx(id).is_some_and(|i| self.is_commander(&self.bf[i])) { continue }
                        if (full || kinds.len() < if a.sac_bounce { 16 } else { 6 }) && !kinds.contains(&kind(id)) {
                            kinds.push(kind(id));
                            xs.push(id as i32);
                        }
                    }
                }
                // --- borg
                if a.station {
                    let mut kinds = self.crew_of(p, m.id);
                    kinds.dedup_by_key(|c| (c.0, c.1, c.2));
                    let done = d.r.station.as_ref().map_or(false, |s| m.charge >= s.n) && !d.r.mana.iter().any(|a| a.per_charge);
                    xs = if done { vec![] } else { kinds.iter().rev().take(if full { usize::MAX } else { 8 }).map(|c| c.3 as i32).collect() };
                }
                for x in xs {
                    let a = Action::Ability(m.id, k as u8, x);
                    if self.legal(p, a) { out.push(a) }
                }
            }
            // --- blocks
            if self.any.loans { for k in 0..self.lent_acts(i).len() { let a = Action::Ability(m.id, LENT + k as u8, 0); if !(instant && self.lent_acts(i)[k].1.sorcery) && self.legal(p, a) { out.push(a) } } }
            if m.stage && self.legal(p, Action::Ability(m.id, STAGE, 0)) { out.push(Action::Ability(m.id, STAGE, 0)) }
            if m.types & CREATURE != 0 { best.push((self.creature_value(i), m.id)) }
        }
        if q.gy_cards {
            for (i, &c) in q.gy.iter().enumerate() {
                for k in 0..self.def(c).r.act.len() {
                    let a = Action::GyAbility(i, k as u8);
                    // --- staples
                    if instant && self.def(c).r.act[k].sorcery { continue }
                    if self.legal(p, a) { out.push(a) }
                }
            }
        }
        if self.any.guile { out.extend(self.hasten_options(p, full)) }
        for &k in &self.deck(p).combos {
            let c = &self.db.combos[k];
            if !c.triggered && (c.instant || !instant) && self.combo_ready(p, k) { out.push(Action::Combo(k)) }
        }
        if !instant && self.deck(p).looper && self.loop_ready(p) { out.push(Action::Loop) }
        if !instant && self.deck(p).looper && self.legal(p, Action::Swift) { out.push(Action::Swift) }
        for (i, &c) in q.hand.iter().enumerate() {
            for (k, a) in self.def(c).r.act.iter().enumerate() {
                if a.zone == Zone::Hand && a.cost.x > 0 {
                    out.extend((matches!(a.fx.first(), Some(Fx::Recover { .. })) as i32..=if full { MOST } else { 8 }).map(|x| Action::HandAbilityX(i, k as u8, x)).take_while(|&h| self.legal(p, h)));
                    continue;
                }
                let h = Action::HandAbility(i, k as u8);
                // --- xyris and ivy (`guide_line`: only together with what the mana is for)
                if self.any.feast && !full && self.lives_on_draws(p) && Self::is_guide(self.def(c), k) { continue }
                // (a card is suspended whenever it could be cast)
                let fast = matches!(a.fx.first(), Some(Fx::Suspend { .. })) && self.quick(p, c) && !self.only_sorcery_timing(p);
                if a.zone == Zone::Hand && !(instant && a.sorcery && !fast) && self.legal(p, h) { out.push(h) }
            }
            if instant && !self.def(c).r.cycle_do.is_empty() && (full || !self.def(c).r.filler || self.own_turn_next(p) && self.trades(p)) && self.legal(p, Action::Cycle(i)) { out.push(Action::Cycle(i)) }
        }
        // --- named (Forge Anew: equip in one's own turn whenever one likes)
        if !instant || self.any.named && self.active == p && self.has(p, |r| r.equip_fast) {
            best.sort_by(|a, b| b.0.total_cmp(&a.0));
            for m in self.bf.iter().filter(|m| m.ctrl == p && self.def(m.card).r.equip.is_some()) {
                // --- names2 (what it is torn off would be sacrificed)
                if !full && self.def(m.card).r.binds && m.attached != 0 { continue }
                // --- sephiroth (and the best that aren't modified yet)
                let plain: Vec<(f32, u32)> = if self.any.cells && !full && m.attached == 0 && self.arms(p, m.card) { best.iter().skip(3).filter(|b| self.idx(b.1).is_some_and(|i| self.bf[i].kw & MODIFIED == 0)).take(2).copied().collect() } else { vec![] };
                for (_, t) in best.iter().take(if full { usize::MAX } else { 3 }).chain(&plain) {
                    let a = Action::Equip(m.id, *t);
                    if self.legal(p, a) { out.push(a) }
                }
                let off = Action::Equip(m.id, 0);
                if m.attached != 0 && (full || self.phase == Phase::Main2) && self.legal(p, off) { out.push(off) }
                // Skullclamp: something it kills
                if let Some(Num::Lit(k)) = self.def(m.card).r.equip.as_ref().map(|q| &q.t).filter(|_| !full) {
                    if let Some(t) = best.iter().rev().take(best.len().saturating_sub(3)).find(|x| *k < 0 && self.idx(x.1).is_some_and(|i| self.bf[i].t + k <= 0)) {
                        let a = Action::Equip(m.id, t.1);
                        if self.legal(p, a) { out.push(a) }
                    }
                }
            }
            for (i, &c) in q.hand.iter().enumerate().filter(|_| !instant) {
                if self.def(c).r.cycle.is_some() && (full || !self.def(c).r.filler || self.trades(p)) && self.legal(p, Action::Cycle(i)) { out.push(Action::Cycle(i)) }
            }
        }
        out
    }
    /// Does this play spend a cheap removal spell on a creature that only makes mana? It is there for what wins the game: a commander, a piece of a
    /// combo, a creature that is worth something without its mana. (Any small creature: Giada -0.4 +- 0.4 points; g: after the play.)
    /// Unless it opens the way: the attack then kills somebody, or brings much more than with that blocker there. What it does to the play's gain.
    fn removal_for_mana(&self, p: u8, a: Action, g: &Game, w: &[f32; 4]) -> f32 {
        if !self.takes_mana(p, a, g) { return 0.0 }
        if !self.attack_ahead() || self.active != p { return -20.0 }
        let after = |g: &Game| { let mut h = g.probe(); h.attack_now(); (h.pl.iter().filter(|q| q.alive).count(), h.score(p, w) - g.score(p, w)) };
        let (with, without) = (after(g), after(self));
        if with.0 < without.0 || with.1 > without.1 + OPENS { (with.1 - without.1).max(0.0) } else { -20.0 }
    }
    /// Is this play a cheap removal spell, and what it took (g: after the play) a small creature that makes mana?
    fn takes_mana(&self, p: u8, a: Action, g: &Game) -> bool {
        if self.depth > 0 || self.playout || g.over { return false }
        let Some((f, _)) = a.cast() else { return false };
        let Some(d) = self.from_card(p, f).map(|c| self.def(c)) else { return false };
        // (one target, also of a mode or with something for its controller: Reality Shift, Suspend)
        fn takes(x: Option<&Fx>, aimed: bool) -> bool {
            match x {
                Some(Fx::Remove { how: How::Destroy | How::Exile, to }) => matches!(to, Sel::Target(_)) || aimed && matches!(to, Sel::It),
                Some(Fx::Aim { fx, .. }) => takes(fx.first(), true),
                Some(Fx::Choose { of, .. }) => of.iter().any(|o| takes(o.first(), false)),
                Some(Fx::SuspendTarget { .. }) => true,
                _ => false,
            }
        }
        if d.types & (INSTANT | SORCERY) == 0 || d.mv > 3 || !takes(d.r.spell.first(), false) { return false }
        (0..self.bf.len()).find(|&i| self.bf[i].ctrl != p && g.idx(self.bf[i].id).is_none()).is_some_and(|i| {
            let m = &self.bf[i];
            m.types & CREATURE != 0 && self.mana_at(i) > 0 && self.creature_value(i) < 4.0 && !self.is_commander(m) && !self.deck(m.ctrl).pieces.get(m.card as usize).is_some_and(|x| *x)
        })
    }
    /// The end step of the turn before p's own.
    pub(crate) fn own_turn_next(&self, p: u8) -> bool { self.end_step && self.rung && self.opps(self.active).first() == Some(&p) }
    /// (nobody draws from the last cards of a library without need)
    fn trades(&self, p: u8) -> bool { self.pl[p as usize].library.len() >= 8 }
    /// Cycling a card that only stands in for another one (`Rules::filler`): worth the same whatever a trial would draw, so the copy draws nothing.
    fn trade_filler(&self, p: u8, a: Action) -> Option<Game> {
        let Action::Cycle(h) = a else { return None };
        let r = &self.def(self.pl[p as usize].hand[h]).r;
        if !r.filler || self.pl[p as usize].library.is_empty() { return None }
        let mut g = self.probe();
        g.pl[p as usize].hand.remove(h);
        let k = g.cycle_cost(p, self.pl[p as usize].hand[h], *r.cycle.as_ref().unwrap());
        g.pay(p, &k, None, 0);
        Some(g)
    }
    /// What a trial of a play can't see: that it is better now, or after the attack.
    fn in_time(&self, p: u8, a: Action) -> f32 {
        let hand = &self.pl[p as usize].hand;
        match a {
            // the land for this turn, when there is no other in hand (once a land has been played, for the next turn: with mana that no spell in hand has a use for)
            Action::Cycle(k) if (self.def(hand[k]).r.cycle_to.is_some() || self.def(hand[k]).r.filler) && self.lands(p) < 7 && !hand.iter().any(|&c| self.def(c).types & LAND != 0)
                && (self.pl[p as usize].land_drops > 0 || self.castable(p).is_empty()) => 2.5,
            // cards are drawn after the attack that looks at the top of the library first (Hermes with a Bird)
            Action::Cast(f, _) if self.phase == Phase::Main1 && self.from_card(p, f).is_some_and(|c| self.def(c).draws) && self.attack_scries(p) => -4.0,
            _ => 0.0,
        }
    }
    /// Can p attack this turn with a creature that scries by it?
    fn attack_scries(&self, p: u8) -> bool {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).flat_map(|m| self.def(m.card).r.trig.iter().map(move |t| (m.id, t)))
            .filter(|(_, t)| t.on == Ev::AttackWith && matches!(t.fx.first(), Some(Fx::Scry { .. })))
            .any(|(id, t)| (0..self.bf.len()).any(|i| {
                let m = &self.bf[i];
                m.ctrl == p && m.types & CREATURE != 0 && !m.tapped && (!m.sick || m.kw & HASTE != 0) && m.kw & CANT_ATTACK == 0 && self.fits_at(&t.f, i, p, id)
            }))
    }
    /// Every action with its gain over passing, best first. The gain includes what the mana left over can still buy:
    /// one card at a time, the biggest would always go first and strand the rest.
    pub fn ranked(&self, p: u8, acts: Vec<Action>) -> Vec<(f32, Action)> {
        let w = self.weights(p);
        let base = self.score(p, &w);
        // mana that floats is worth what it buys, counted below (`still_buys`), not something by itself
        let pool = |g: &Game| 0.25 * (g.pl[p as usize].pool.iter().sum::<i32>().min(12) as f32);
        let ritual = self.active == p && self.pl[p as usize].pool_stays == 0 && !self.rare(KEEP_RED).any(|m| m.ctrl == p);
        let floats = |g: &Game| if ritual && !g.over { (pool(g) - pool(self)).max(0.0) } else { 0.0 };
        let plain = std::cell::OnceCell::new();
        let tried: Vec<(f32, Action, Game)> = acts.into_iter().map(|a| {
            if let Some(g) = self.trade_filler(p, a) { return (g.score(p, &w) - base + FRESH, a, g) }
            let mut g = self.probe();
            g.act(p, a);
            if self.active == p && (self.adds_combat(p, a) || g.wakes() > self.wakes()) {
                // with the combat it adds, against what was coming anyway
                g.coming();
                let mut o = self.probe();
                o.coming();
                return (g.score(p, &w) - o.score(p, &w), a, g);
            }
            // --- hermes (with the attack that comes next)
            if self.mirrors(p, a) { return (self.mirror_gain(p, &g, &w), a, g) }
            let more = self.walker_more(p, a, &g, &w) - if self.any.leaders || self.any.named { self.blitz_regret(p, a) } else { 0.0 };
            if self.pays_in_combat(p, a) {
                // together with the attack, against attacking without it
                let fight = |g: &mut Game| { g.attack_now(); if g.bf.iter().any(|m| m.robot) { g.end_copies() } };
                fight(&mut g);
                let v = self.with_loan(p, a, &g, g.score(p, &w), &w) + more;
                // (the same for each of these plays: worked out once)
                let without = || { let mut o = self.probe(); fight(&mut o); o.score(p, &w) };
                return (v - if self.depth == 0 { *plain.get_or_init(without) } else { without() }, a, g);
            }
            let v = self.with_loan(p, a, &g, g.score(p, &w), &w) + more;
            // --- vren
            let v = if self.any.vren { v - self.too_soon(p, &g) } else { v };
            // --- axonil
            let v = if self.any.burn { v + self.lays_on(p, a) } else { v };
            let v = match self.removal_for_mana(p, a, &g, &w) { n if n < 0.0 => v.min(base) + n, n => v + n };
            let v = v + self.growth_stopped(p, a, &g, &w);
            if let Some((u, h)) = self.sequel(p, &g, v, &w) { return (u - base - floats(&h), a, h) }
            (v - base - floats(&g), a, g)
        }).collect();
        let mut v: Vec<(f32, Action)> = if self.pl[p as usize].greedy || self.active != p {
            tried.iter().map(|t| (t.0, t.1)).collect()
        } else {
            // what each card in hand gains now; for those not castable yet, a typical gain for the cost
            let mut worth: Vec<(CardId, f32)> = vec![];
            for (gain, a, _) in &tried {
                if let Some((f, _)) = a.cast() {
                    let c = self.from_card(p, f).unwrap();
                    match worth.iter_mut().find(|x| x.0 == c) { Some(x) => x.1 = x.1.max(*gain), None => worth.push((c, *gain)) }
                }
            }
            let later = |c: CardId| {
                let d = self.def(c);
                if d.extra && self.phase == Phase::Main1 { return 0.0 }
                if let Some(v) = d.r.later { return v }
                if self.awaited(p, c) { return self.aura_later(p, c) }
                if d.copier { return 0.0 }
                if d.types & (LAND | INSTANT | SORCERY) != 0 || d.cost.x > 0 { 0.0 } else { 0.8 * d.mv as f32 }
            };
            let value = |c: CardId| worth.iter().find(|x| x.0 == c).map_or_else(|| later(c), |x| x.1);
            let now = self.still_buys(p, &value);
            let total = |gain: f32, g: &Game, a: Action| {
                let gain = gain + if self.depth == 0 { self.in_time(p, a) } else { 0.0 };
                let floats = |g: &Game| g.pl[p as usize].pool.iter().sum::<i32>();
                let rest = if g.over || !g.pl[p as usize].alive { 0.0 } else if gain <= EPS && floats(g) > floats(self) {
                    // a ritual: only for what its colours pay for
                    let can = g.castable(p);
                    let buys = g.still_buys(p, &|c| if can.contains(&c) { value(c) } else { 0.0 });
                    // or another combat
                    if ritual && self.phase == Phase::Main2 && self.depth == 0 && self.pl[p as usize].hand.iter().any(|&c| self.def(c).extra) { buys.max(g.extra_gain(p, &w)) } else { buys }
                } else { g.still_buys(p, &value) };
                let rest = if self.depth == 0 && !self.playout && self.deck(p).looper && !g.over { rest.max(self.found_buys(p, g, &w)) } else { rest };
                // a play that is no good by itself (a ritual) must buy more than passing on it would
                // (one that buys another card is paid for: what is left over may find a use as well)
                let gain = gain + if ritual && gain <= EPS && rest > now + 1.0 { (pool(g) - pool(self)).max(0.0) } else { 0.0 };
                if gain > EPS { gain + rest } else { (gain + rest - now).min(gain + rest) }
            };
            let one: Vec<f32> = tried.iter().map(|(gain, a, g)| total(*gain, g, *a)).collect();
            let choice = self.depth == 0 && !self.playout && self.deck(p).looper && one.iter().filter(|x| **x > EPS).count() > 1;
            tried.iter().zip(&one).map(|((_, a, _), &one)| {
                if !choice || !self.digs_deeper(p, *a) { return (one, *a) }
                // what it turns up is chance: the mean of several draws
                let more: f32 = (1..4u64).map(|k| {
                    let mut g = self.probe();
                    g.rng.0 ^= k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
                    g.act(p, *a);
                    total(g.score(p, &w) - base - floats(&g), &g, *a)
                }).sum();
                ((one + more) / 4.0, *a)
            }).collect()
        };
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v
    }
    /// A planeswalker cast before combat (g: after it): what its best ability adds to the attack that comes next, past what it is worth without one.
    fn walker_more(&self, p: u8, a: Action, g: &Game, w: &[f32; 4]) -> f32 {
        if self.depth > 0 || self.active != p || !self.attack_ahead() || g.over || !g.pl[p as usize].alive || g.bf.len() > BIG { return 0.0 }
        let Some(c) = a.cast().and_then(|(f, _)| self.from_card(p, f)) else { return 0.0 };
        if self.def(c).types & PLANESWALKER == 0 { return 0.0 }
        let new = |id: u32| self.idx(id).is_none() && g.idx(id).is_some_and(|i| g.bf[i].ctrl == p && g.bf[i].types & PLANESWALKER != 0);
        // what the attack brings from there
        let fight = |g: &Game| { let mut h = g.probe(); h.attack_now(); h.score(p, w) - g.score(p, w) };
        let plain = fight(g);
        g.actions(p, false).into_iter().filter(|b| matches!(b, Action::Ability(id, ..) if new(*id))).take(8).map(|b| {
            let mut h = g.probe();
            h.act(p, b);
            if h.over { 0.0 } else { fight(&h) - plain }
        }).fold(0.0, f32::max)
    }
    /// What the creatures that p's play takes from the others (g: after it; one that p has only borrowed is somebody else's) would have gained by themselves within a round: a commander that finds an Aura
    /// for each one cast is worth its removal before it wears them.
    pub(crate) fn growth_stopped(&self, p: u8, a: Action, g: &Game, w: &[f32; 4]) -> f32 {
        if self.depth > 0 || g.over { return 0.0 }
        let Some(d) = a.cast().and_then(|(f, _)| self.from_card(p, f)).map(|c| self.def(c)) else { return 0.0 };
        if d.types & CREATURE != 0 { return 0.0 }
        (0..self.bf.len()).filter(|&i| self.side(i) != p && self.bf[i].types & CREATURE != 0).map(|i| (i, self.growth(i))).filter(|x| x.1 > 0.0 && g.idx(self.bf[x.0].id).is_none())
            .map(|(i, v)| w[self.side(i) as usize] * v).sum()
    }
    /// What a creature's own triggers add to it in a round, roughly, as in `creature_value`.
    fn growth(&self, i: usize) -> f32 {
        let m = &self.bf[i];
        if m.blank { return 0.0 }
        self.def(m.card).r.trig.iter().filter(|t| !matches!(t.on, Ev::EnterSelf | Ev::DieSelf | Ev::CountersPut)).flat_map(|t| t.fx.iter()).map(|f| match f {
            // the Aura cast and the one found
            Fx::FetchAura => AURAS,
            Fx::Counters { to: Sel::Src, n } => 1.7 * self.num(n, &self.ctx(m.ctrl, self.view(i))).clamp(0, 3) as f32,
            _ => 0.0,
        }).sum()
    }
    /// After a play (g, worth v): an ability that it made usable at once (a creature with haste that taps, haste for those that are
    /// there), if using it is better still.
    fn sequel(&self, p: u8, g: &Game, v: f32, w: &[f32; 4]) -> Option<(f32, Game)> {
        if self.depth > 0 || self.playout || self.active != p || g.over || !g.pl[p as usize].alive || g.bf.len() > BIG { return None }
        let could = |id: u32| self.idx(id).is_some_and(|i| self.bf[i].ctrl == p && self.fresh(&self.bf[i]));
        let ids: Vec<u32> = g.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0 && !m.blank && g.fresh(m) && g.acts(m).iter().any(|a| a.tap && a.sac_f.is_none()) && !could(m.id)).map(|m| m.id).collect();
        if ids.is_empty() { return None }
        let acts: Vec<Action> = g.actions(p, false).into_iter().filter(|a| matches!(a, Action::Ability(id, ..) if ids.contains(id))).take(8).collect();
        acts.into_iter().map(|a| { let mut h = g.probe(); h.act(p, a); (h.score(p, w), h) }).filter(|x| x.0 > v + EPS).max_by(|a, b| a.0.total_cmp(&b.0))
    }
    /// Evasion for a turn (`Act::before`): before p's attack with it, if it hasn't got it yet; at instant speed only once somebody attacks (`tricks`).
    fn opens_way(&self, p: u8, i: usize, a: &Act, instant: bool) -> bool {
        let m = &self.bf[i];
        let new = a.fx.iter().any(|f| matches!(f, Fx::Pump { kw, .. } if kw.0 & !m.kw != 0));
        let hastens = a.fx.iter().any(|f| matches!(f, Fx::Pump { kw, .. } if kw.0 & HASTE != 0)) && m.types & CREATURE != 0 && m.sick && !m.tapped && m.kw & CANT_ATTACK == 0;
        // --- named
        let new = new || a.fx.iter().any(|f| matches!(f, Fx::Brisk { .. })) && !m.brisk;
        // (what makes a crowd greater: with somebody to attack)
        if matches!(a.fx.first(), Some(Fx::Shape { pt: Some(_), to: Sel::Each(_), .. })) { return !instant && self.active == p && self.attack_ahead() && self.bf.iter().any(|m| m.ctrl == p && self.can_attack(m)) }
        if matches!(a.fx.first(), Some(Fx::Gate)) { return !instant && self.active == p && self.attack_ahead() && self.opps(p).into_iter().any(|q| self.alive().into_iter().all(|r| self.pl[r as usize].life <= self.pl[q as usize].life)) && self.bf.iter().any(|m| m.ctrl == p && m.p > 0 && m.past == 0 && self.can_attack(m)) }
        // --- names3 (a counter with evasion for any creature that attacks: Minas Morgul; its own size: PuPu UFO)
        if let Some(Fx::Aim { fx, .. }) = a.fx.first() { if let Some(Fx::KeywordCounter { kw, .. }) = fx.first() { return !instant && self.active == p && self.attack_ahead() && self.bf.iter().any(|m| m.ctrl == p && m.p > 0 && m.kw & kw.0 == 0 && self.can_attack(m)) } }
        let new = new || matches!(a.fx.first(), Some(Fx::Shape { pt: Some(_), to: Sel::Src, .. }));
        new && !instant && self.active == p && self.attack_ahead() && (self.can_attack(m) || hastens)
    }
    fn pays_in_combat(&self, p: u8, a: Action) -> bool {
        let card = match a {
            Action::At(_, _, t) if self.is_loan_target(p, t) => return self.attack_ahead() && self.active == p,
            // (the same spell on a creature of p's own is judged in the same way as on one that it takes)
            Action::At(_, _, t) if self.seizes(p) && self.idx(t).is_some_and(|i| self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0) => return self.attack_ahead() && self.active == p,
            // --- xyris and ivy (whatever Ivy's player puts on a creature of their own may change this turn's attack)
            Action::At(_, _, t) if self.any.ivy && self.aims_first(p, false) && self.idx(t).is_some_and(|i| self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0) => return self.attack_ahead() && self.active == p,
            Action::Cast(f, _) | Action::At(f, ..) => self.from_card(p, f),
            Action::Ability(id, _, _) => self.idx(id).map(|i| self.bf[i].card),
            Action::GyAbility(g, _) => self.pl[p as usize].gy.get(g).copied(),
            Action::Equip(e, _) => self.idx(e).map(|i| self.bf[i].card),
            _ => None,
        };
        if !self.attack_ahead() || self.active != p { return false }
        // a creature that taps for its ability doesn't attack
        if let Action::Ability(id, k, _) = a {
            let m = &self.bf[self.idx(id).unwrap()];
            if m.p > 0 && self.can_attack(m) && self.acts(m).get(k as usize).map_or(false, |a| a.or_attack) { return true }
            // --- moves
            if self.acts(m).get(k as usize).is_some_and(|a| a.before) { return true }
        }
        // (magar.rs) a spell that is a creature, with haste for it or something to wear
        if self.any.notes && self.notes_now(p, a) { return true }
        // an equipment that is a creature by itself: is it better on another one this turn?
        let good = |c: CardId| match a {
            Action::Equip(..) => self.bf.len() <= BIG && (self.def(c).r.equip.as_ref().map_or(false, |q| q.reconfigure.is_some()) || self.any.cells && self.arms(p, c)),
            _ => self.def(c).r.overrun || self.awaited(p, c) || matches!(a, Action::Cast(..)) && self.starts_loop(p, c),
        };
        let dash = |c: CardId| matches!(a, Action::Cast(_, 1)) && self.def(c).r.other.as_ref().is_some_and(|k| k.dash || k.blitz);
        // --- staples (blitz; haste for everybody)
        if self.any.leaders && self.rushes_in(p, a) { return true }
        card.map_or(false, |c| good(c) || dash(c))
    }
    /// The active player still has a combat this turn.
    pub fn attack_ahead(&self) -> bool {
        self.phase == Phase::Main1 || self.more.contains(&Phase::Combat) || self.back == Some(Phase::Main1)
    }
    fn adds_combat(&self, p: u8, a: Action) -> bool {
        matches!(a, Action::Cast(f, _) if self.from_card(p, f).is_some_and(|c| self.brings_combat(p, c))) || self.any.arms && self.battles(a)
    }
    /// A card that adds a combat: by itself, or as lands onto the battlefield with Moraug there.
    fn brings_combat(&self, p: u8, c: CardId) -> bool {
        let d = self.def(c);
        d.extra || self.any.alena && d.r.spell.iter().any(|f| matches!(f, Fx::Search { to: To::Battlefield, .. })) && self.land_wakes(p)
    }
    /// The pilot doesn't cast this yet: tricks wait for combat, additional combats until the creatures have attacked.
    pub fn waits(&self, p: u8, a: Action) -> bool {
        if let (true, Action::Ability(id, k, _)) = (self.any.voltron, a) {
            let m = &self.bf[self.idx(id).unwrap()];
            if m.attached != 0 && self.def(m.card).r.act.get(k as usize).is_some_and(|a| a.bounce) && !self.search_again(p, m.card) { return true }
        }
        if self.loan_waits(p, a) { return true }
        // --- staples (another combat: once the creatures have attacked)
        if self.any.arms && self.phase == Phase::Main1 && self.battles(a) { return true }
        // --- named3 (Aggravated Assault with creatures that make Treasures: what two dozen combats don't win, more won't either)
        if self.any.arms && self.fought_enough() && self.battles(a) { return true }
        if self.any.notes && self.law & ONE_SPELL != 0 && a.cast().is_some() && self.copy_first(p) { return true }
        let taken = matches!(a, Action::At(_, _, t) if self.seizes(p) && self.is_loan_target(p, t));
        a.cast().is_some_and(|(f, _)| self.from_card(p, f).is_some_and(|c| {
            let d = self.def(c);
            (d.r.trick && !taken || matches!(a, Action::Cast(_, HALF)) && !d.r.half_mode && d.half.is_some_and(|h| self.def(h).types & INSTANT != 0)) && self.phase != Phase::Combat || d.extra && self.phase == Phase::Main1
                || self.any.alena && d.r.spell.iter().any(|f| matches!(f, Fx::Search { to: To::Battlefield, .. })) && self.lands_wait(p)
        }))
    }
    /// On a copy: the additional combats that are still to come, up to the next main phase.
    pub fn coming(&mut self) {
        let from = self.phase;
        let ok = |g: &Game| !g.over && g.pl[g.active as usize].alive;
        if self.extra_combat > 0 && ok(self) {
            self.extra_combat -= 1;
            self.combats(None);
        }
        // --- named3 (one after the second main phase)
        if self.any.named && from == Phase::Main2 && self.more.is_empty() { self.late_combat(); }
        while ok(self) && self.more.first() == Some(&Phase::Combat) {
            self.more.remove(0);
            self.phase = Phase::Combat;
            self.combats(None);
        }
        self.phase = from;
    }
    /// What p's mana can still buy, roughly.
    pub fn prospects(&self, p: u8) -> f32 {
        self.still_buys(p, &|c| {
            if self.awaited(p, c) { return self.aura_later(p, c) }
            let d = self.def(c);
            if let Some(v) = d.r.later { return v }
            if d.copier || d.r.trick || d.types & LAND != 0 || d.cost.x > 0 { return 0.0 }
            if d.types & PERMANENT != 0 || d.extra { 0.8 * d.mv as f32 } else { 0.4 * d.mv as f32 }
        })
    }
    /// The best that a card adding a combat makes of this position after an attack (nothing cast: 0).
    pub(crate) fn extra_gain(&self, p: u8, w: &[f32; 4]) -> f32 {
        let acts = self.actions(p, false).into_iter().filter(|&a| self.adds_combat(p, a));
        let base = self.score(p, w);
        acts.map(|a| {
            let mut g = self.probe();
            // an instant: at the end of the combat
            if matches!(a, Action::Cast(f, _) if g.from_card(p, f).is_some_and(|c| g.def(c).types & INSTANT != 0)) { g.phase = Phase::Combat }
            g.act(p, a);
            g.coming();
            g.score(p, w) - base
        }).fold(0.0, f32::max)
    }
    /// A card in p's hand adds a combat, and there is mana for it.
    pub(crate) fn pays_combat(&self, p: u8) -> bool {
        // --- staples
        if self.any.arms && self.can_battle(p) { return true }
        (0..self.pl[p as usize].hand.len()).any(|k| {
            let (f, c) = (From::Hand(k), self.pl[p as usize].hand[k]);
            let r = &self.def(c).r;
            let xs = if r.spree.is_empty() { 0..2 } else { 1..2 };
            self.brings_combat(p, c) && xs.into_iter().filter(|&x| x == 0 || r.other.is_some() || !r.spree.is_empty()).any(|x| self.can_pay(p, &self.spell_cost(p, c, f, x), Some(&self.card_view(c, p)), 0))
        })
    }
    /// An instant in p's hand counts the attacking creatures, and this play takes the mana for it: is it better to attack first?
    pub(crate) fn kept_for_attack(&self, p: u8, a: Action) -> bool {
        if self.phase != Phase::Main1 || self.depth > 0 || !self.attack_ahead() { return false }
        let counts = |g: &Game| (0..g.pl[p as usize].hand.len()).find(|&k| { let d = g.def(g.pl[p as usize].hand[k]); d.types & INSTANT != 0 && counts_attackers(&d.r.spell) } && g.payable(p, k));
        let Some(k) = counts(self) else { return false };
        let card = self.pl[p as usize].hand[k];
        if matches!(a, Action::Cast(From::Hand(h), _) if h == k) { return true }
        let w = self.weights(p);
        let v = [true, false].map(|now| {
            let mut g = self.trial();
            if now { g.act(p, a) }
            g.settle();
            if g.over || !g.pl[p as usize].alive { return g.score(p, &w) }
            g.phase = Phase::Combat;
            let att = g.choose_attacks();
            if let Some(k) = counts(&g).filter(|&k| att.len() > 1 && g.pl[p as usize].hand[k] == card) {
                for &(id, q) in &att { if let Some(i) = g.idx(id) { g.bf[i].attacking = Some(q) } }
                g.act(p, Action::Cast(From::Hand(k), g.def(card).plain_x()));
                for m in &mut g.bf { m.attacking = None }
            }
            if !att.is_empty() { g.combat(&att) }
            g.phase = Phase::Main2;
            if !now && !g.over && g.legal(p, a) { g.act(p, a) }
            g.score(p, &w)
        });
        v[1] > v[0] + EPS
    }
    fn payable(&self, p: u8, k: usize) -> bool {
        let c = self.pl[p as usize].hand[k];
        self.can_pay(p, &self.spell_cost(p, c, From::Hand(k), 0), Some(&self.card_view(c, p)), 0)
    }
    /// Is this play worse than keeping its mana for a card that adds a combat once the creatures have attacked?
    fn better_kept(&self, p: u8, a: Action) -> bool {
        if self.phase != Phase::Main1 || self.depth > 0 || !self.pl[p as usize].hand.iter().any(|&c| self.brings_combat(p, c)) && !(self.any.arms && self.can_battle(p)) { return false }
        let pays = |g: &Game| g.pays_combat(p);
        if !pays(self) || !self.bf.iter().any(|m| self.can_attack(m)) { return false }
        let w = self.weights(p);
        let mut now = self.probe();
        now.act(p, a);
        if now.over || pays(&now) { return false }
        let mut first = self.probe();
        let v = [&mut now, &mut first].map(|g| {
            g.phase = Phase::Combat;
            g.combats(None);
            g.phase = Phase::Main2;
            if g.over || !g.pl[p as usize].alive { g.score(p, &w) } else { g.score(p, &w) + g.extra_gain(p, &w) }
        });
        v[1] > v[0] + EPS
    }
    pub fn attack_now(&mut self) {
        if self.over || !self.pl[self.active as usize].alive { return }
        self.phase = Phase::Combat;
        let a = self.choose_attacks();
        if !a.is_empty() { self.combat(&a) }
    }
    /// The most value that the mana still available pays for, among the cards in hand and the commander.
    pub(crate) fn still_buys(&self, p: u8, value: &dyn Fn(CardId) -> f32) -> f32 {
        let mana = self.mana_available(p).min(24) as usize;
        if mana == 0 || self.pl[p as usize].sealed { return 0.0 }
        let q = &self.pl[p as usize];
        let mut best = [0.0f32; 25];
        let mut from: Vec<(From, CardId)> = q.hand.iter().enumerate().map(|(i, &c)| (From::Hand(i), c)).collect();
        from.extend(self.at_home(p));
        from.extend(q.exile.iter().enumerate().filter(|(_, e)| e.until >= self.turn).map(|(i, e)| (From::Exile(i), e.card)));
        for (f, c) in from {
            let v = value(c);
            if v <= EPS || (self.law != 0 || self.any.vren || self.any.staples) && !self.may_cast_for(p, c, None, self.def(c).plain_x()) { continue }
            let k = self.spell_cost(p, c, f, self.def(c).plain_x()).mv() as usize;
            let one = self.law & ONE_SPELL != 0;
            for m in (k..=mana).rev() { best[m] = best[m].max(if one { v } else { best[m - k] + v }) }
        }
        0.9 * best[mana]
    }
    /// Surveil: leave it on top?
    pub fn wants_on_top(&self, p: u8, c: CardId) -> bool {
        // --- staples (Yuriko: each opponent loses its mana value)
        if self.any.leaders && self.def(c).mv >= 4 && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::TopToHand)))) { return true }
        self.hand_value(p, c, self.lands(p), self.mana_available(p).max(self.lands(p))) >= 1.0
    }
    /// A landfall card that is worth casting before this turn's land.
    fn before_land(&self, p: u8, land: From) -> Option<Action> {
        // --- axonil
        if self.any.burn { if let Some(a) = self.heat_first(p, land) { return Some(a) } }
        // --- staples
        if self.any.staples { if let Some(a) = self.dig_before_land(p) { return Some(a) } }
        // (not one that hurts whoever plays the land: Zo-Zu)
        let hurts = |t: &Trig| matches!(t.fx.first(), Some(Fx::Damage { to: Sel::ItsController, .. }));
        let landfall = |c: CardId| self.def(c).r.trig.iter().any(|t| t.on == Ev::Enter && !hurts(t) && t.f.0.iter().any(|f| f.types & LAND != 0));
        if !self.pl[p as usize].hand.iter().any(|&c| landfall(c)) { return None }
        let acts = self.actions(p, false).into_iter().filter(|a| matches!(a, Action::Cast(f, _) if self.from_card(p, *f).map_or(false, landfall))).collect();
        self.ranked(p, acts).first().filter(|r| r.0 > EPS).map(|r| r.1)
    }
    /// A land that returns another one (Izzet Boilerworks): first use the mana of the one that goes.
    fn before_bounce_land(&self, p: u8, f: From) -> Option<Action> {
        let d = self.def(self.from_card(p, f)?);
        if !d.r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(|f| matches!(f, Fx::ReturnLand))) { return None }
        if self.bf.iter().any(|m| m.ctrl == p && m.types & LAND != 0 && m.tapped) { return None }
        let mut acts = self.actions(p, false);
        // (tricks wait for combat here too)
        acts.retain(|&a| !self.waits(p, a));
        self.ranked(p, acts).first().filter(|r| r.0 > EPS).map(|r| r.1)
    }
    /// Does this seat search (Monte Carlo)?
    pub(crate) fn searches(&self, p: u8) -> bool { self.mc.is_some_and(|m| m.seats >> p & 1 == 1) }
    pub fn main_phase(&mut self) {
        self.main_plays();
        if self.phase == Phase::Main2 && !self.is_human(self.active) { self.guard_again() }
    }
    /// The end of p's second main phase: Equipment that protects and costs nothing to move (Lightning Greaves) goes on the creature that would be missed most,
    /// whatever it was moved for before (an attack, a spell or ability that must target its bearer).
    fn guard_again(&mut self) {
        let p = self.active;
        const SAFE: u64 = SHROUD | HEXPROOF | INDESTRUCTIBLE;
        let all: Vec<(u32, u64)> = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && m.types & CREATURE == 0)
            .filter_map(|m| self.def(m.card).r.equip.as_ref().filter(|q| q.aura.is_none() && q.kw.0 & SAFE != 0).map(|q| (m.id, q.kw.0 & SAFE))).collect();
        for (e, kw) in all {
            if self.over || !self.pl[p as usize].alive { return }
            let Some(now) = self.idx(e).map(|i| self.bf[i].attached) else { continue };
            // (what the bearer has from it doesn't count, and what is safe anyway needs no guard)
            let worth = |i: usize| self.stake(i) + if self.is_commander(&self.bf[i]) { 2.0 } else { 0.0 } - if self.bf[i].id == now { 0.8 } else { 0.0 };
            let best = (0..self.bf.len()).filter(|&i| {
                let m = &self.bf[i];
                m.ctrl == p && self.side(i) == p && m.types & CREATURE != 0 && m.until.is_none() && !m.crewed && (m.id == now || m.kw & kw == 0 && self.free_equip(p, e, m.id))
            }).map(|i| (worth(i), self.bf[i].id)).fold(None, |b: Option<(f32, u32)>, x| if b.is_none_or(|b| x.0 > b.0 + EPS || x.1 == now && x.0 > b.0 - EPS) { Some(x) } else { b });
            if let Some((_, t)) = best.filter(|b| b.1 != now) { self.act(p, Action::Equip(e, t)) }
        }
    }
    fn main_plays(&mut self) {
        let p = self.active;
        let (card, ability) = (self.awaits.take(), self.awaits_use.take());
        // what waited until the borrowed creature had fought comes first now, or the mana goes elsewhere and it is never removed
        let mut due = (self.phase == Phase::Main2 && (card.is_some() || ability.is_some()) && self.bf.iter().enumerate().any(|(i, m)| m.ctrl == p && m.types & CREATURE != 0 && self.side(i) != p)).then_some((card, ability));
        if self.is_human(p) { return self.human_main(p) }
        // (the others at a table with such a seat play as they always do)
        let searches = self.searches(p);
        // (by the card: what flickers itself is a new object each time)
        let mut used: Vec<(CardId, u8)> = vec![];
        // (an Equipment to and fro between two creatures, each time a little better: enough is enough)
        let mut worn: Vec<u32> = vec![];
        for _ in 0..80 {
            if self.over || !self.pl[p as usize].alive || self.named.third.ended { return }
            // --- vren
            if let Some(a) = self.silence_first(p) { self.act(p, a); continue }
            // --- staples
            if self.any.staples { if let Some(a) = self.hush_first(p) { self.act(p, a); continue } }
            // --- xyris and ivy
            if self.any.feast { if let Some(a) = self.beacon_line(p) { self.act(p, a); continue } }
            if let Some(f) = self.pick_land(p).filter(|_| !self.lands_wait(p)) {
                if let Some(a) = self.before_land(p, f).or_else(|| self.before_bounce_land(p, f)) {
                    self.act(p, a);
                    continue;
                }
                self.act(p, Action::Land(f));
                continue;
            }
            // --- axonil
            if self.any.burn { if let Some(a) = self.awaken(p) { self.act(p, a); continue } }
            if !searches { if let Some(a) = self.free_dig(p) { self.act(p, a); continue } }
            let mut acts = self.actions(p, false);
            // --- borg
            acts.retain(|&a| !self.waits(p, a) && !self.grave_waits(p, a));
            let ability = |g: &Game, a: Action| match a { Action::Ability(id, k, _) => g.idx(id).map(|i| (g.bf[i].card, k)), _ => None };
            if self.bf.len() > HEAP { acts.retain(|&a| ability(self, a).is_none_or(|u| used.iter().filter(|x| **x == u).count() < AGAIN)) }
            acts.retain(|a| !matches!(a, Action::Equip(e, _) if worn.iter().filter(|x| *x == e).count() >= WORN));
            self.keep_for_loop(p, &mut acts);
            if self.any.voltron { acts.retain(|&a| !self.strips(p, a)) }
            if self.phase == Phase::Main1 { acts.retain(|a| !self.is_station(a)) }
            // --- xyris and ivy
            let guide = if self.any.feast { self.guide_line(p) } else { None };
            if acts.is_empty() && guide.is_none() {
                let Some(b) = self.station_first(p) else { return };
                for a in b { if self.legal(p, a) { self.act(p, a) } }
                continue;
            }
            // (a seat that searches sees no more than the next play in its list either, and its playouts don't look for these steps)
            let ahead = self.last_steps(p);
            if let Some((a, true)) = ahead {
                self.act(p, a);
                continue;
            }
            // --- xyris and ivy
            if self.any.feast { if let Some(a) = self.kill_line(p) { self.act(p, a); continue } }
            if self.any.notes && !searches { if let Some(a) = self.strike_line(p) { self.act(p, a); continue } }
            let mut r = self.ranked(p, acts);
            if let Some((a, false)) = ahead { if let Some(x) = r.iter_mut().find(|x| x.1 == a) { x.0 += 6.0 } r.sort_by(|a, b| b.0.total_cmp(&a.0)); }
            if self.any.voltron && !searches {
                while r.first().is_some_and(|x| x.0 > EPS && self.keep_for_later(p, x.0, x.1)) { r.remove(0); }
                if r.is_empty() { return }
            }
            if self.any.aims { self.keep_loot(p, &mut r) }
            self.save_for_end_step(p, &mut r, EPS);
            // --- vren
            if self.any.vren { r.retain(|x| !self.tribute_waits(p, x.1)) }
            // --- axonil
            if self.any.burn {
                self.after_him(p, &mut r);
                self.hold_back(p, &mut r);
                self.pings_last(p, &mut r, EPS);
                if let Some(a) = self.fury(p, &r) { self.act(p, a); continue }
            }
            while r.first().is_some_and(|x| self.idle_ritual(p, x.0, x.1)) { r.remove(0); }
            // --- xyris and ivy
            if self.any.ivy && !searches { if let Some(a) = self.freed_first(p, &r) { self.act(p, a); continue } }
            if let Some((_, a, b)) = guide.filter(|g| r.first().is_none_or(|x| g.0 > x.0)) {
                self.act(p, a);
                self.settle();
                if !self.over && self.legal(p, b) { self.act(p, b) }
                continue;
            }
            if r.is_empty() { return }
            let a = match self.mc.filter(|m| m.seats >> p & 1 == 1) {
                Some(mc) => self.mc_main(p, &r, mc),
                None => if r[0].0 > EPS { r[0].1 } else { Action::Pass },
            };
            let a = due.take().and_then(|(c, b)| r.iter().find(|x| x.0 > EPS && (b == Some(x.1) || c.is_some() && x.1.cast().is_some_and(|(f, _)| self.from_card(p, f) == c)))).map_or(a, |x| x.1);
            let a = self.burst(p, a).unwrap_or(a);
            if a == Action::Pass && !self.over {
                if let Some(b) = self.station_first(p) {
                    for a in b { if self.legal(p, a) { self.act(p, a) } }
                    continue;
                }
            }
            if self.depth == 0 && !self.over && (a == Action::Pass || self.phase == Phase::Main2) && !self.outlets(p).0.is_empty() {
                let mut g = self.probe();
                if a != Action::Pass { g.act(p, a) }
                let w = self.weights(p);
                // before combat only what ends the game: the creatures can attack first
                let last = self.phase == Phase::Main2 || !self.attack_ahead();
                if let Some(at) = self.volley(p, g.score(p, &w), &|g| if last { g.score(p, &w) } else { -1e6 }) {
                    self.fire(p, &at);
                    continue;
                }
            }
            if self.over { return }
            let a = if a == Action::Pass || !searches && (self.better_after_combat(p, a) || self.better_kept(p, a) || self.better_copied(p, a) || self.kept_for_attack(p, a)) { Action::Pass }
            else if !searches && self.attack_first(p, a) {
                self.awaits = match a.cast() { Some((From::Hand(k), _)) => Some(self.pl[p as usize].hand[k]), _ => None };
                if let Action::Ability(..) = a { self.awaits_use = Some(a) }
                Action::Pass
            } else {
                let a = self.stack_first(p, a, &r).unwrap_or(a);
                let a = self.cast_first(p, a, &r).unwrap_or(a);
                let a = self.host_first(p, a, &r).unwrap_or(a);
                // --- xyris and ivy
                let a = if self.any.feast { self.wheel_last(p, a, &r).unwrap_or(a) } else { a };
                if self.any.ivy && a != Action::Pass && !searches && self.pump_kills(p, a) { Action::Pass } else if self.any.ivy { self.watcher_first(p, a, &r).or_else(|| self.body_first(p, a, &r)).unwrap_or(a) } else { a }
            };
            let a = self.second_main(p, &r, a);
            let (later, lean) = if searches || a == Action::Pass { (false, false) } else { self.narrow_pays(p, a) };
            if later {
                self.awaits = match a.cast() { Some((From::Hand(k), _)) => Some(self.pl[p as usize].hand[k]), _ => None };
                return
            }
            if a == Action::Pass { return }
            (self.awaits, self.awaits_use) = (None, None);
            used.extend(ability(self, a));
            if let Action::Equip(e, _) = a { worn.push(e) }
            self.lean = lean;
            self.act(p, a);
            self.lean = false;
        }
    }
    /// Cards for cards by a spell that untaps the lands which paid for it: first of all, while they are untapped. (A trial sees a card leave the hand,
    /// and not that the worst two are discarded.) Before it only what makes something of its cast (Hermes), if there is mana for both.
    fn free_dig(&self, p: u8) -> Option<Action> {
        let q = &self.pl[p as usize];
        if self.depth > 0 || q.library.len() < 12 || q.hand.len() < 3 || self.law & (ONE_SPELL | ONE_NONCREATURE) != 0 { return None }
        q.hand.iter().enumerate().find_map(|(k, &c)| {
            let d = self.def(c);
            if d.types & (INSTANT | SORCERY) == 0 || !d.r.spell.iter().any(|f| matches!(f, Fx::Draw { .. })) { return None }
            let v = self.card_view(c, p);
            let n = d.r.spell.iter().find_map(|f| if let Fx::UntapLands { n } = f { Some(self.num(n, &self.ctx(p, v))) } else { None })?;
            let a = Action::Cast(From::Hand(k), 0);
            if self.phase == Phase::Main1 && d.draws && self.attack_scries(p) || !self.legal(p, a) { return None }
            // (it untaps nothing but lands)
            let paid = self.plan(p, &self.spell_cost(p, c, From::Hand(k), 0), Some(&v), 0, true)?;
            if paid.life > 0 || paid.used.len() as i32 > n || paid.used.iter().any(|&i| self.bf[i].types & LAND == 0) { return None }
            Some(self.before_dig(p, a, c, &v).unwrap_or(a))
        })
    }
    fn before_dig(&self, p: u8, dig: Action, c: CardId, v: &View) -> Option<Action> {
        let hosts = |b: Action| matches!(b, Action::Cast(f, _) if self.from_card(p, f).is_some_and(|h| h != c && self.def(h).types & PERMANENT != 0
            && self.def(h).r.trig.iter().any(|t| t.on == Ev::Cast && self.fits(&t.f, v, p, 0))));
        let acts: Vec<Action> = self.actions(p, false).into_iter().filter(|&b| hosts(b) && !self.waits(p, b)).collect();
        if acts.is_empty() { return None }
        let w = self.weights(p);
        let both = |x: Action, y: Action| {
            let y = match y { Action::Cast(f, n) => (self.from_card(p, f)?, f, n), _ => return None };
            let mut g = self.probe();
            g.act(p, x);
            let f = if let From::Hand(_) = y.1 { From::Hand(g.pl[p as usize].hand.iter().position(|&h| h == y.0)?) } else { y.1 };
            let y = Action::Cast(f, y.2);
            g.legal(p, y).then(|| { g.act(p, y); g.score(p, &w) })
        };
        let b = self.ranked(p, acts).first().filter(|r| r.0 > EPS)?.1;
        (both(b, dig)? > both(dig, b)? + 0.3).then_some(b)
    }
    /// A spell that a creature's mana for some spells only could pay for (Giada): does it wait until after the attack, and does that mana pay for it now?
    /// Only for what the other mana then buys, with this turn's attack counted: the creature can't block afterwards, and what is cast late (another Angel
    /// that makes the attackers bigger) misses the attack.
    fn narrow_pays(&self, p: u8, a: Action) -> (bool, bool) {
        let no = (false, false);
        let Some((f, x)) = a.cast() else { return no };
        let Some(c) = self.from_card(p, f) else { return no };
        if self.depth > 0 || self.playout || !self.any_narrow(p) { return no }
        let v = self.card_view(c, p);
        let early = self.phase == Phase::Main1;
        if !self.sources(p, Some(&v), 0).iter().any(|s| { let m = &self.bf[s.i]; m.types & CREATURE != 0 && self.narrow(s.i) && (!early || m.kw & VIGILANCE != 0 && self.can_attack(m)) }) { return no }
        if early && !matches!(f, From::Hand(_) | From::Cmd) { return no }
        let w = self.weights(p);
        let tapped = |g: &Game| g.bf.iter().filter(|m| m.ctrl == p && m.tapped).count();
        // the score after everything else that is still worth casting
        let rest = |g: &mut Game| {
            for _ in 0..4 {
                if g.over { break }
                let Some(b) = g.ranked(p, g.actions(p, false)).first().filter(|r| r.0 > EPS).map(|r| r.1) else { break };
                g.act(p, b);
            }
            g.score(p, &w)
        };
        let mut now = self.probe();
        now.act(p, a);
        if now.over { return no }
        if early { now.attack_now() }
        now.phase = Phase::Main2;
        let mut then = self.probe();
        if early {
            then.attack_now();
            then.phase = Phase::Main2;
        }
        if now.over || then.over || !then.pl[p as usize].alive { return no }
        let b = match f {
            From::Hand(_) => match then.pl[p as usize].hand.iter().position(|&h| h == c) { Some(k) => Action::Cast(From::Hand(k), x), None => return no },
            _ => a,
        };
        let b = if let Action::At(_, _, t) = a { if let Some((f, x)) = b.cast() { Action::At(f, x, t) } else { b } } else { b };
        if !then.legal(p, b) { return no }
        then.lean = true;
        then.act(p, b);
        then.lean = false;
        if !early && tapped(&now) == tapped(&then) && now.mana_available(p) == then.mana_available(p) { return no }
        let better = rest(&mut then) > rest(&mut now) + 0.5;
        (better && early, better && !early)
    }
    fn any_narrow(&self, p: u8) -> bool { (0..self.bf.len()).any(|i| { let m = &self.bf[i]; m.ctrl == p && !m.tapped && m.types & CREATURE != 0 && self.narrow(i) }) }
    /// A ritual that looks worth a little by itself (v), but whose mana then pays for nothing.
    fn idle_ritual(&self, p: u8, v: f32, a: Action) -> bool {
        if v <= EPS || self.depth > 0 { return false }
        // --- staples (or an ability that makes mana without tapping: Vivi Ornitier)
        let act = self.any.watches && matches!(a, Action::Ability(id, k, _) if self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|x| matches!(x.fx.first(), Some(Fx::AddMix { .. } | Fx::AddFor { .. } | Fx::Cube))));
        let Some((f, _)) = a.cast().or(act.then_some((From::Top, 0))) else { return false };
        if !act && !self.from_card(p, f).is_some_and(|c| self.def(c).types & (INSTANT | SORCERY) != 0 && self.def(c).r.spell.iter().any(|f| matches!(f, Fx::AddMana { .. }))) { return false }
        let mut g = self.probe();
        g.act(p, a);
        let more = g.pl[p as usize].pool.iter().sum::<i32>() - self.pl[p as usize].pool.iter().sum::<i32>();
        if g.over || more <= 0 { return false }
        // (worth more than a little, but only for what it seemed to buy?)
        if v >= 1.0 { let w = self.weights(p); if g.score(p, &w) - self.score(p, &w) - 0.25 * more as f32 >= 1.0 { return false } }
        g.ranked(p, g.actions(p, false)).first().is_none_or(|x| x.0 <= EPS)
    }
    /// An attacker has an ability to pay for as it attacks (Hellkite Charger) and this play would take the mana: is
    /// attacking first worth more? The play can wait for the second main phase.
    fn better_after_combat(&self, p: u8, a: Action) -> bool {
        if self.phase != Phase::Main1 || self.depth > 0 { return false }
        let pays = |g: &Game| g.bf.iter().filter(|m| g.can_attack(m) && !m.blank).any(|m| g.def(m.card).r.trig.iter()
            .any(|t| t.on == Ev::AttackSelf && t.pay.as_ref().map_or(false, |k| g.can_pay(p, k, None, 0))));
        if !pays(self) { return false }
        let w = self.weights(p);
        let mut now = self.probe();
        now.act(p, a);
        if now.over || pays(&now) { return false }
        let mut first = self.probe();
        for g in [&mut now, &mut first] {
            g.phase = Phase::Combat;
            g.combats(None);
        }
        // nothing else was cast in the second copy: only a clearly better combat counts
        first.score(p, &w) > now.score(p, &w) + EPS
    }
    /// This ability takes away many permanents at once.
    fn sweeps_by(&self, id: u32, k: u8) -> bool { self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| matches!(a.fx.first(), Some(Fx::Remove { to: Sel::Each(_), .. }))) }
    /// It aims at one permanent and takes it away.
    fn takes_by(&self, id: u32, k: u8) -> bool {
        // (also as part of something bigger: Teferi's return, what a converted ability does under a condition or after something else, a card turned face up)
        fn takes(f: Option<&Fx>) -> bool {
            match f {
                Some(Fx::As { fx, .. } | Fx::Watch { fx } | Fx::Track { fx, .. } | Fx::May { fx } | Fx::Times { fx, .. } | Fx::If { then: fx, .. }) => takes(fx.first()),
                // --- staples
                Some(Fx::OnceMay { fx } | Fx::ToWeak { fx } | Fx::MaySac { then: fx, .. }) => takes(fx.first()),
                Some(Fx::Ricochet { .. }) => true,
                // --- moves and tally (counters taken off it make it weaker)
                Some(Fx::Pays { fx, .. } | Fx::Unless { fx, .. }) => takes(fx.first()),
                Some(Fx::Modes { .. } | Fx::Control { to: Sel::Target(_), .. } | Fx::Uncount { to: Sel::Target(_), .. } | Fx::Put { to: Sel::Target(_), .. } | Fx::Carry { from: Sel::Target(_), .. }) => true,
                _ => matches!(f, Some(Fx::Remove { to: Sel::Target(_), .. } | Fx::ShuffleAway { .. } | Fx::Rift { .. } | Fx::Wane { .. } | Fx::BounceOwn { .. } | Fx::Damage { to: Sel::Target(_) | Sel::AnyTarget, .. } | Fx::Aim { .. } | Fx::Choose { .. })),
            }
        }
        let Some((i, a)) = self.idx(id).and_then(|i| Some((i, self.act_at(i, k)?))) else { return false };
        let up = self.bf[i].orig.filter(|_| matches!(a.fx.first(), Some(Fx::Unmask))).map_or(&[][..], |c| &self.def(c).r.turned_up[..]);
        // (or its price is counters, which may come off what is borrowed)
        a.unmark.is_some() || a.fx.iter().chain(up).any(|f| takes(Some(f)))
    }
    /// The creatures that attack for p now or could, but work for somebody else (`side`).
    pub(crate) fn borrowed(&self, p: u8) -> Vec<u32> {
        (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl == p && m.p > 0 && m.types & CREATURE != 0 && self.side(i) != p && (m.attacking.is_some() || self.can_attack(m) && self.opps(p).into_iter().any(|q| self.may_attack(m, q))) }).map(|i| self.bf[i].id).collect()
    }
    /// Creature `id` can't do for p in g what it can here: it is gone or, if it is borrowed, weaker or out of the fight (turned into something else, tapped).
    fn spent(&self, g: &Game, id: u32, lent: &[u32]) -> bool {
        let (Some(i), Some(j)) = (self.idx(id), g.idx(id)) else { return true };
        let (m, k) = (&self.bf[i], &g.bf[j]);
        lent.contains(&id) && (k.p < m.p || k.attacking.is_none() && (m.attacking.is_some() || !g.can_attack(k)))
    }
    /// The same as `attack_first` for an ability (Nevinyrral's Disk, Aethersquall Ancient). The attack goes by what is left after it.
    fn attack_before(&self, p: u8, a: Action, id: u32, k: u8) -> bool {
        let lent = self.borrowed(p);
        if !self.sweeps_by(id, k) && !(self.takes_by(id, k) && !lent.is_empty()) { return false }
        let ready: Vec<u32> = self.bf.iter().filter(|m| m.p > 0 && self.can_attack(m)).map(|m| m.id).collect();
        if ready.is_empty() { return false }
        let mut now = self.probe();
        now.act(p, a);
        now.settle();
        if now.over || !ready.iter().any(|&id| self.spent(&now, id, &lent)) { return false }
        let w = self.weights(p);
        now.attack_now();
        // (both are looked at after combat: what is left in hand counts for less then)
        now.phase = Phase::Main2;
        let mut first = self.probe();
        first.awaits_use = Some(a);
        first.attack_now();
        first.phase = Phase::Main2;
        if first.over || !first.pl[p as usize].alive { return first.over && first.pl[p as usize].alive && !now.over }
        if !first.legal(p, a) { return false }
        first.act(p, a);
        first.settle();
        first.score(p, &w) > now.score(p, &w) + EPS
    }
    /// This spell takes creatures of p's that could attack: would they do more by attacking first?
    pub(crate) fn attack_first(&self, p: u8, a: Action) -> bool {
        if self.phase != Phase::Main1 || self.depth > 0 { return false }
        if let Action::Ability(id, k, _) = a { return self.attack_before(p, a, id, k) }
        let Some((From::Hand(k), x)) = a.cast() else { return false };
        let card = self.pl[p as usize].hand[k];
        let lent = self.borrowed(p);
        if self.def(card).types & (INSTANT | SORCERY) == 0 && lent.is_empty() { return false }
        let ready: Vec<u32> = self.bf.iter().filter(|m| m.p > 0 && self.can_attack(m)).map(|m| m.id).collect();
        if ready.is_empty() { return false }
        let mut now = self.probe();
        now.act(p, a);
        if now.over || !ready.iter().any(|&id| self.spent(&now, id, &lent)) { return false }
        let least = if lent.iter().any(|&id| self.spent(&now, id, &lent)) { -EPS } else { EPS };
        let w = self.weights(p);
        now.attack_now();
        // (both are looked at after combat: what is left in hand counts for less then)
        now.phase = Phase::Main2;
        let mut first = self.probe();
        first.attack_now();
        first.phase = Phase::Main2;
        if first.over || !first.pl[p as usize].alive { return first.over && first.pl[p as usize].alive && !now.over }
        let Some(k) = first.pl[p as usize].hand.iter().position(|&c| c == card) else { return false };
        let a = if let Action::At(_, _, t) = a { Action::At(From::Hand(k), x, t) } else { Action::Cast(From::Hand(k), x) };
        if !first.legal(p, a) { return false }
        first.act(p, a);
        // (a tie: what is borrowed fights, it is gone next turn; the life of somebody whom p's commander kills sooner may count for nothing)
        first.score(p, &w) > now.score(p, &w) + least
    }
    /// At the end of a turn, everyone but its player may use instants they have the mana for.
    pub fn end_step_instants(&mut self) { self.end_step_but(None) }
    /// `done`: this player has already acted (in a copy).
    pub(crate) fn end_step_but(&mut self, done: Option<u8>) {
        for p in self.opps(self.active) {
            if done == Some(p) { continue }
            if self.is_human(p) { self.human_end(p); continue }
            for _ in 0..5 {
                if self.over || !self.pl[p as usize].alive || (self.mana_available(p) == 0 && self.pl[p as usize].energy == 0 && !self.free_end_step(p) && !self.free_burn(p)) { break }
                let mut acts = self.actions(p, true);
                if self.any.voltron { acts.retain(|&a| self.patience(p, a).is_none()) }
                acts.retain(|&a| !self.grave_waits(p, a));
                let mut r = self.ranked(p, acts);
                // --- xyris and ivy
                if self.any.feast { for x in &mut r { x.0 += self.tops_now(p, x.1) } r.sort_by(|a, b| b.0.total_cmp(&a.0)) }
                if self.opps(self.active).first() != Some(&p) { self.save_for_end_step(p, &mut r, EPS); self.hold_back(p, &mut r) }
                let a = r.first().filter(|x| x.0 > EPS).map_or(Action::Pass, |x| x.1);
                let a = self.second_end(p, &r, a);
                if a == Action::Pass { break }
                say!(self, " {} at the end of the turn:", self.name(p));
                self.act(p, a)
            }
        }
    }

    // ---- combat
    /// The pieces of a deck that wins with its spells: a few points of damage aren't worth one of them, only a player is.
    fn stays_home(&self, m: &Perm) -> bool {
        if !self.deck(m.ctrl).looper || m.blank || self.def(m.card).engine <= 0.0 && self.perm_mana(m) <= 0 { return false }
        let all: i32 = self.bf.iter().filter(|x| x.ctrl == m.ctrl && self.can_attack(x)).map(|x| x.p.max(0)).sum();
        !self.opps(m.ctrl).iter().any(|&q| self.pl[q as usize].life <= all)
    }
    pub(crate) fn attack_options(&self) -> Vec<Vec<(u32, u8)>> {
        let mut out = self.attacks_now();
        // --- sephiroth
        if self.any.cells { self.attacks_as_sevens(&mut out) }
        // --- axonil
        if self.any.burn && self.led_by_heat(self.active) { for o in self.last_blows(self.active) { if !out.contains(&o) { out.push(o) } } }
        out
    }
    pub(crate) fn attacks_now(&self) -> Vec<Vec<(u32, u8)>> {
        let p = self.active;
        let mine: Vec<usize> = (0..self.bf.len()).filter(|&i| self.can_attack(&self.bf[i]) && !self.stays_home(&self.bf[i])).collect();
        let mut out: Vec<Vec<(u32, u8)>> = vec![vec![]];
        if mine.is_empty() { return out }
        if self.one_fighter() { return self.all_settled(self.single_attacks()) }
        let opps = self.opps(p);
        let safe = |i: usize, q: u8| {
            let a = &self.bf[i];
            let d = self.def(a.card);
            if hits_for(a) <= 0 && d.trig_mask & 1 << Ev::AttackSelf as u32 == 0 { return false }
            !self.bf.iter().any(|b| b.ctrl == q && self.may_block(b, a) && a.kw & INDESTRUCTIBLE == 0
                && (hits_for(b) >= a.t || b.kw & DEATHTOUCH != 0) && !(b.t <= a.p && b.kw & INDESTRUCTIBLE == 0 && self.def(b.card).mv > d.mv))
        };
        for &q in &opps {
            let s: Vec<(u32, u8)> = mine.iter().filter(|&&i| safe(i, q)).map(|&i| (self.bf[i].id, q)).collect();
            let a: Vec<(u32, u8)> = mine.iter().filter(|&&i| hits_for(&self.bf[i]) > 0 || self.def(self.bf[i].card).trig_mask & 1 << Ev::AttackSelf as u32 != 0).map(|&i| (self.bf[i].id, q)).collect();
            // the vigilant and the strongest only: keeps the rest home
            let mut half = s.clone();
            half.sort_by_key(|(id, _)| -self.bf[self.idx(*id).unwrap()].p);
            half.truncate(s.len().div_ceil(2));
            for o in [s, a, half] { if !o.is_empty() && !out.contains(&o) { out.push(o) } }
        }
        if opps.len() > 1 && mine.len() > 1 {
            // each creature where it is safe, enough on the first player to kill, the rest on the next
            for (k, &q) in opps.iter().enumerate() {
                let k_dmg = self.strength(p);
                let mut left = (self.pl[q as usize].life + k_dmg - 1) / k_dmg;
                let r = opps[(k + 1) % opps.len()];
                let mut o = vec![];
                let mut m = mine.clone();
                m.sort_by_key(|&i| -self.bf[i].p);
                for i in m {
                    if left > 0 && hits_for(&self.bf[i]) > 0 {
                        o.push((self.bf[i].id, q));
                        left -= hits_for(&self.bf[i]);
                    } else if safe(i, r) { o.push((self.bf[i].id, r)) }
                }
                if left <= 0 && !out.contains(&o) { out.push(o) }
            }
            // --- wort (an army: everybody at once, a blocker each counted off)
            if let Some(o) = self.kills_all(&mine, &opps) { if !out.contains(&o) { out.push(o) } }
            else if self.depth == 0 { for o in self.kills_some(&mine, &opps, &safe) { if !out.contains(&o) { out.push(o) } } }
            let spread: Vec<(u32, u8)> = mine.iter().filter_map(|&i| opps.iter().find(|&&q| safe(i, q)).map(|&q| (self.bf[i].id, q))).collect();
            if !out.contains(&spread) { out.push(spread) }
        }
        if self.any.limits { return self.all_settled(out) }
        out
    }
    fn all_settled(&self, all: Vec<Vec<(u32, u8)>>) -> Vec<Vec<(u32, u8)>> {
        let mut out: Vec<Vec<(u32, u8)>> = vec![];
        for o in all { let o = self.settled(o); if !out.contains(&o) { out.push(o) } }
        out
    }
    pub fn choose_attacks(&mut self) -> Vec<(u32, u8)> {
        let mut a = if self.is_human(self.active) { self.human_attacks() } else { self.choose_attacks_freely() };
        if self.over { return vec![] }
        if self.is_human(self.active) { return a }
        if self.any.limits { return self.settled(a) }
        let q = a.first().map(|x| x.1).or_else(|| self.opps(self.active).into_iter().min_by_key(|&q| self.pl[q as usize].life));
        if let Some(q) = q {
            for m in &self.bf {
                if m.kw & MUST_ATTACK != 0 && self.can_attack(m) && !a.iter().any(|x| x.0 == m.id) { a.push((m.id, q)) }
            }
        }
        self.goaded_attacks(&mut a);
        a
    }
    fn choose_attacks_freely(&mut self) -> Vec<(u32, u8)> {
        let p = self.active;
        let mut opts = self.attack_options();
        if opts.len() == 1 { return opts.into_iter().next().unwrap() }
        // (hundreds of creatures: within a trial the first attack will do, otherwise one combat is looked at for each of the largest attacks)
        let mob = self.bf.len() > MOB;
        if mob && self.depth > 0 { return opts.swap_remove(1) }
        if mob { opts.sort_by_key(|o| std::cmp::Reverse(o.len())); opts.truncate(AGAIN); if !opts.contains(&vec![]) { opts.push(vec![]) } }
        let w = self.weights(p);
        let try_it = |o: Vec<(u32, u8)>| {
            let mut g = self.probe();
            g.phase = Phase::Combat;
            if !o.is_empty() {
                let first = g.next_id;
                g.combat(&o);
                for _ in 0..if mob { 0 } else { 3 } {
                    if g.extra_combat == 0 || g.over { break }
                    g.extra_combat -= 1;
                    g.untap_attackers();
                    let again = g.once_more(&o, first);
                    if again.is_empty() { break }
                    g.combat(&again);
                }
            }
            // what waits for the second main phase takes the opponents' creatures too
            if let Some(a) = self.awaits_use {
                g.phase = Phase::Main2;
                if !g.over && g.pl[p as usize].alive && g.legal(p, a) { g.act(p, a); g.settle() }
            }
            (g.score(p, &w), o)
        };
        // (nothing is better than winning now: the first such attack will do)
        let mc = self.searches(p);
        let mut r: Vec<(f32, Vec<(u32, u8)>)> = vec![];
        for o in opts {
            r.push(try_it(o));
            if !mc && r[r.len() - 1].0 >= WON { return r.pop().unwrap().1 }
        }
        if self.depth == 0 && !self.playout && !mob {
            // from the best of these, one group of equal creatures at a time: another player, or home
            r.sort_by(|a, b| b.0.total_cmp(&a.0));
            let mut best = r[0].clone();
            let mut mine: Vec<(u32, CardId, i32)> = self.bf.iter().filter(|m| self.can_attack(m) && !self.stays_home(m)).map(|m| (m.id, m.card, m.p)).collect();
            mine.sort_by_key(|m| (-m.2, m.1));
            mine.truncate(16);
            for _ in 0..2 {
                let start = best.0;
                for (k, &(id, card, pw)) in mine.iter().enumerate() {
                    let at = best.1.iter().find(|x| x.0 == id).map(|x| x.1);
                    // the same creature doing the same was just tried
                    if k > 0 && mine[k - 1].1 == card && mine[k - 1].2 == pw && best.1.iter().find(|x| x.0 == mine[k - 1].0).map(|x| x.1) == at { continue }
                    for q in self.opps(p).into_iter().map(Some).chain([None]) {
                        if q == at { continue }
                        let mut o: Vec<(u32, u8)> = best.1.iter().copied().filter(|x| x.0 != id).collect();
                        if let Some(q) = q { o.push((id, q)) }
                        if self.any.limits { o = self.settled(o); if o == best.1 { continue } }
                        let x = try_it(o);
                        if x.0 > best.0 + 0.05 { best = x }
                    }
                }
                if best.0 <= start { break }
            }
            if best.0 > r[0].0 { r.insert(0, best) }
        }
        r.sort_by(|a, b| b.0.total_cmp(&a.0));
        if let Some(mc) = self.mc.filter(|m| m.seats >> p & 1 == 1) { return self.mc_attack(p, r, mc) }
        // --- xyris and ivy
        if self.any.ivy && self.depth == 0 { if let Some(x) = self.pump_attack(p, &r[0].1).filter(|x| x.1 > r[0].0 + 0.05) { return x.2 } }
        self.second_attack(p, r)
    }
    /// The most this combat could take from q with these blocks: what is on the table (double strike, more combats, commander damage, poison) and,
    /// with `more`, what the attacker's open mana could add to the attacker where it does most: abilities that pump, and a small trick.
    fn worst_case(&self, q: u8, blocks: &[(u32, u8, Vec<u32>)], more: bool) -> i32 {
        let p = self.active;
        let times = |m: &Perm| self.combat_times(m.id, Some(q)) * self.strength(p) * if m.kw & DOUBLE != 0 { 2 } else { 1 };
        let mut extra = 0;
        if more {
            let mana = self.mana_available(p);
            let mut best = 0;
            for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
                for a in self.acts(m) {
                    let Some(Fx::Pump { p: Num::Lit(n @ 1..), to, .. }) = a.fx.first() else { continue };
                    let c = a.cost.mv();
                    if a.tap && m.tapped || c > mana || a.cost.e as i32 > self.pl[p as usize].energy || a.charge > m.charge || a.cond.as_ref().is_some_and(|f| !self.cond(f, &self.ctx(p, self.view(self.idx(m.id).unwrap())))) { continue }
                    let k = if a.tap || a.once || a.sac { 1 } else if a.charge > 0 { m.charge / a.charge } else if a.cost.e > 0 { self.pl[p as usize].energy / a.cost.e as i32 } else if c > 0 { mana / c } else { 1 };
                    let on = match to { Sel::Each(_) => blocks.iter().filter(|b| b.1 == q && b.2.is_empty()).count().max(1) as i32, Sel::Src => blocks.iter().any(|b| b.0 == m.id && b.1 == q) as i32, _ => 1 };
                    best = best.max(n * k * on);
                }
            }
            // (a trick: about what one card adds)
            extra = best + if mana > 0 && !self.pl[p as usize].hand.is_empty() { 3 } else { 0 };
        }
        // (poison for each creature that hits)
        let venom: Vec<(i32, &Filter, u32)> = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).flat_map(|m| self.def(m.card).r.trig.iter().filter(|t| t.on == Ev::Hit)
            .filter_map(move |t| match t.fx.first() { Some(Fx::Poison { n, .. }) => Some((*n, &t.f, m.id)), _ => None })).collect();
        let (mut sum, mut top, mut poison) = (0, 0, self.pl[q as usize].poison);
        for b in blocks.iter().filter(|b| b.1 == q) {
            let Some(m) = self.idx(b.0).map(|i| &self.bf[i]).filter(|m| m.at == 0 && m.kw & MUTE == 0) else { continue };
            let stopped = if b.2.is_empty() { 0 } else if m.kw & TRAMPLE == 0 { i32::MAX / 4 } else {
                b.2.iter().filter_map(|&x| self.idx(x)).map(|i| if m.kw & DEATHTOUCH != 0 { 1 } else { (self.bf[i].t - self.bf[i].dmg).max(0) }).sum()
            };
            let hit = |x: i32| { let n = (hits_for(m) + x).max(0) * times(m) - stopped; if n <= 0 { 0 } else { self.fells(q, m, n) } };
            let (now, then) = (hit(0), hit(extra));
            sum += now;
            top = top.max(then - now);
            if now > 0 && self.any.toxic { poison += self.toxic(&self.view(self.idx(m.id).unwrap())) }
            if now > 0 { poison += venom.iter().filter(|x| self.fits_at(x.1, self.idx(m.id).unwrap(), p, x.2)).map(|x| x.0).sum::<i32>() }
        }
        if poison >= 10 { sum = sum.max(self.pl[q as usize].life) }
        sum + top
    }
    /// The blocks of a player whose creatures are worth more than life: none unless this combat could kill; then the least useful first, and only as
    /// many as it takes.
    fn last_resort_blocks(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        let all = self.pl[q as usize].life;
        let stake = |i: usize| self.stake(i) + if self.is_commander(&self.bf[i]) { 6.0 } else if self.def(self.bf[i].card).engine > 0.0 || self.perm_mana(&self.bf[i]) > 0 { 3.0 } else { 0.0 };
        let mut free: Vec<(f32, usize)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.can_block(&self.bf[i], 0)).map(|i| (stake(i), i)).collect();
        free.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let one = self.one_fighter();
        // against all that could come until its next turn, or if that can't be stopped, without the others' attacks, then this combat alone, then what is on the table
        let (sting, others) = self.reserve_for(q);
        let mut plans = vec![(all - sting - others, true), (all - sting, true), (all, true), (all, false)];
        plans.dedup();
        for (k, &(life, more)) in plans.iter().enumerate() {
            let last = k + 1 == plans.len();
            if self.worst_case(q, blocks, more) < life { if k == 0 { return } else { break } }
            let start: Vec<Vec<u32>> = blocks.iter().map(|b| b.2.clone()).collect();
            let mut left = free.clone();
            loop {
                let now = self.worst_case(q, blocks, more);
                if now < life || one && blocks.iter().any(|b| !b.2.is_empty()) { break }
                // what each block keeps off, up to what is needed, against what it costs
                let mut best: Option<(f32, usize, Vec<usize>)> = None;
                for k in 0..blocks.len() {
                    if blocks[k].1 != q { continue }
                    let a = &self.bf[self.idx(blocks[k].0).unwrap()];
                    let first = blocks[k].2.is_empty();
                    if !first && (a.kw & TRAMPLE == 0 || a.kw & ONE_BLOCKER != 0) { continue }
                    let n = if !first { 1 } else if a.kw & THREE_BLOCKERS != 0 { 3 } else if a.kw & MENACE != 0 { 2 } else { 1 };
                    if n > 1 && (one || a.kw & ONE_BLOCKER != 0) { continue }
                    let can: Vec<usize> = left.iter().map(|x| x.1).filter(|&b| self.may_block(&self.bf[b], a)).collect();
                    if can.len() < n { continue }
                    let mut sets = vec![can[..n].to_vec()];
                    if n == 1 {
                        // the cheapest that survives it, and for a trampler the toughest
                        if let Some(&b) = can.iter().find(|&&b| a.kw & DEATHTOUCH == 0 && hits_for(a) < self.bf[b].t - self.bf[b].dmg) { sets.push(vec![b]) }
                        if a.kw & TRAMPLE != 0 { if let Some(&b) = can.iter().max_by_key(|&&b| self.bf[b].t) { sets.push(vec![b]) } }
                    }
                    for s in sets {
                        let was = blocks[k].2.len();
                        blocks[k].2.extend(s.iter().map(|&b| self.bf[b].id));
                        let off = now - self.worst_case(q, blocks, more);
                        blocks[k].2.truncate(was);
                        if off <= 0 { continue }
                        let cost: f32 = s.iter().map(|&b| { let m = &self.bf[b]; let dies = m.kw & INDESTRUCTIBLE == 0 && (a.kw & DEATHTOUCH != 0 || hits_for(a) >= m.t - m.dmg); stake(b) * if dies { 1.0 } else { 0.15 } + 0.3 }).sum();
                        // (more than is needed counts for little)
                        let need = off.min(now - life + 1);
                        let v = (need as f32 + 0.1 * (off - need) as f32) / cost;
                        if best.as_ref().is_none_or(|x| v > x.0) { best = Some((v, k, s)) }
                    }
                }
                let Some((_, k, s)) = best else { break };
                left.retain(|x| !s.contains(&x.1));
                blocks[k].2.extend(s.iter().map(|&b| self.bf[b].id));
            }
            if self.worst_case(q, blocks, more) < life {
                // what turned out not to be needed, the dearest first
                let mut all: Vec<(f32, usize)> = (0..blocks.len()).filter(|&k| blocks[k].1 == q && !blocks[k].2.is_empty()).map(|k| (blocks[k].2.iter().filter_map(|&x| self.idx(x)).map(stake).sum(), k)).collect();
                all.sort_by(|a, b| b.0.total_cmp(&a.0));
                for (_, k) in all {
                    let was = std::mem::take(&mut blocks[k].2);
                    if self.worst_case(q, blocks, more) >= life { blocks[k].2 = was }
                }
                break
            }
            if !last { for (b, s) in blocks.iter_mut().zip(start) { b.2 = s } }
        }
    }
    pub fn choose_blocks(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        // (in a trial of somebody else's they block as usual: nobody knows that this player blocks so rarely)
        if self.deck(q).spare_blockers && self.depth == 0 && !self.playout {
            self.last_resort_blocks(q, blocks);
            return self.forced_blocks(q, blocks);
        }
        let mut free: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.can_block(&self.bf[i], 0)).collect();
        let one = self.one_fighter();
        if free.is_empty() || one && blocks.iter().any(|b| !b.2.is_empty()) { return }
        // (life that is spoken for: what the table can do to it besides this combat)
        let life = self.pl[q as usize].life;
        let life = if self.depth > 0 || self.playout { life } else { (life - self.reserve_for(q).0).max(1) };
        let (theirs, ours) = (self.strength(self.active), self.strength(q));
        let hit = |m: &Perm| if m.kw & MUTE != 0 { 0 } else { hits_for(m).max(0) } * self.combat_times(m.id, if m.ctrl == q { None } else { Some(q) }) * if m.ctrl == q { ours } else { theirs } * if m.kw & DOUBLE != 0 { 2 } else { 1 };
        let mut order: Vec<usize> = (0..blocks.len()).filter(|&k| blocks[k].1 == q).collect();
        order.sort_by_key(|&k| -hit(&self.bf[self.idx(blocks[k].0).unwrap()]));
        // what the player would lose to it
        let ring = |m: &Perm, n: u8| m.kw & BEARER != 0 && self.pl[m.ctrl as usize].ring >= n;
        let hurts = |m: &Perm| if m.at != 0 { 0 } else { self.fells(q, m, hit(m)) + if ring(m, 4) && hit(m) > 0 { RING_LOSS } else { 0 } };
        // what comes through blockers of this toughness, if it tramples
        let over = |a: &Perm, t: i32| if a.kw & TRAMPLE == 0 || hurts(a) == 0 { 0 } else { self.fells(q, a, (hit(a) - if a.kw & DEATHTOUCH != 0 { 1 } else { t.max(0) }).max(0)) };
        let mut incoming: i32 = order.iter().map(|&k| hurts(&self.bf[self.idx(blocks[k].0).unwrap()])).sum();
        // a deck that wins with its spells, and life to spare for two rounds of everything on the other side: its creatures are pieces
        // of the plan, not worth a trick for a point or two of life
        let easy = self.deck(q).looper && life - incoming >= 2 * self.bf.iter().filter(|m| m.ctrl != q && m.types & CREATURE != 0 && m.kw & CANT_ATTACK == 0).map(|m| m.p.max(0)).sum::<i32>();
        let risk = if easy && !self.pl[self.active as usize].hand.is_empty() && self.mana_available(self.active) > 0 { 0.1 } else { 0.0 };
        // does x (alone, fighting y) kill y?
        let kills = |x: &Perm, y: &Perm| {
            let first = |m: &Perm| m.kw & (FIRST | DOUBLE) != 0;
            let calm = |m: &Perm| m.ctrl == q && self.def(m.card).r.safe_block;
            let raw = |x: &Perm, y: &Perm| y.kw & INDESTRUCTIBLE == 0 && !calm(x) && !calm(y) && x.p > 0 && (x.kw & DEATHTOUCH != 0 || hit(x) >= y.t - y.dmg);
            raw(x, y) && !(first(y) && !first(x) && raw(y, x))
        };
        // y dies to x's death trigger, if x dies first (Cacophony Scamp)
        let spite = |x: &Perm, y: &Perm| !x.blank && self.def(x.card).r.trig.iter().filter(|t| t.on == Ev::DieSelf).flat_map(|t| &t.fx).any(|f| matches!(f, Fx::Damage { n, to: Sel::AnyTarget | Sel::Target(_), .. }
            if self.num(n, &self.ctx(x.ctrl, self.view(self.idx(x.id).unwrap()))) + hit(x) >= y.t - y.dmg)) && y.kw & INDESTRUCTIBLE == 0;
        // (asked for again and again below)
        let known: Vec<std::cell::Cell<f32>> = vec![std::cell::Cell::new(f32::NAN); self.bf.len()];
        let stake = |i: usize| { if known[i].get().is_nan() { known[i].set(self.stake_to(i, q)) } known[i].get() };
        for &k in &order {
            if one && blocks.iter().any(|b| !b.2.is_empty()) { break }
            let ai = self.idx(blocks[k].0).unwrap();
            let a = &self.bf[ai];
            // (life to spare, `easy`: a little life and a trade count for little)
            let ease = if easy { 0.2 } else { 1.0 };
            let saved = ease * (life_value(life - (incoming - hurts(a)).min(life - 1).max(0)) - life_value((life - incoming).max(0)));
            // what blockers of this toughness keep off, if it tramples over them
            let through = |a: &Perm, t: i32| {
                ease * (life_value(life - (incoming - hurts(a) + over(a, t)).min(life - 1).max(0)) - life_value((life - incoming).max(0)))
            };
            // the spell that is cast if this one connects
            let saved = saved + a.noted.map_or(0.0, |c| 0.5 * self.note_value(a.ctrl, c));
            let av = if easy { 0.3 } else { 1.0 } * 0.8 * stake(ai);
            let mut best: Option<(f32, Vec<usize>)> = None;
            if a.kw & (MENACE | THREE_BLOCKERS) == 0 {
                for &b in &free {
                    let m = &self.bf[b];
                    if !self.may_block(m, a) { continue }
                    let v = if a.kw & TRAMPLE != 0 { through(a, m.t - m.dmg) } else { saved } + if kills(m, a) { av } else if self.sends_home(m) { 0.5 * av } else { 0.0 } - if kills(a, m) || kills(m, a) && spite(a, m) || ring(a, 3) { stake(b) + 0.3 } else if risk > 0.0 { risk * stake(b) } else { 0.0 };
                    if v > 0.0 && best.as_ref().map_or(true, |x| v > x.0) { best = Some((v, vec![b])) }
                }
            }
            if best.as_ref().map_or(true, |x| x.0 < av) && free.len() <= 14 && !one && a.kw & (ONE_BLOCKER | THREE_BLOCKERS) == 0 {
                for (n, &b) in free.iter().enumerate() {
                    for &c in &free[n + 1..] {
                        let (x, y) = (&self.bf[b], &self.bf[c]);
                        if !self.may_block(x, a) || !self.may_block(y, a) || a.kw & INDESTRUCTIBLE != 0 { continue }
                        let dead = x.p + y.p >= a.t - a.dmg || (x.kw | y.kw) & DEATHTOUCH != 0;
                        if !dead && a.kw & MENACE == 0 { continue }
                        let (vx, vy) = (stake(b) + 0.3, stake(c) + 0.3);
                        let loss = if ring(a, 3) || a.kw & DEATHTOUCH != 0 && a.p >= 2 || hit(a) >= x.t + y.t { vx + vy }
                            // one power with deathtouch still kills one of them
                            else if a.kw & DEATHTOUCH != 0 && a.p > 0 { vx.max(vy) }
                            else if hit(a) >= x.t.min(y.t) { (if a.p >= x.t { vx } else { 0.0 }).max(if a.p >= y.t { vy } else { 0.0 }) } else { 0.0 };
                        let v = if a.kw & TRAMPLE != 0 { through(a, x.t + y.t - x.dmg - y.dmg) } else { saved } + if dead { av } else { 0.0 } - loss;
                        if v > 0.0 && best.as_ref().map_or(true, |z| v > z.0) { best = Some((v, vec![b, c])) }
                    }
                }
            }
            if let Some((_, b)) = best {
                incoming -= hurts(a) - over(a, b.iter().map(|&i| self.bf[i].t).sum());
                free.retain(|x| !b.contains(x));
                blocks[k].2 = b.iter().map(|&i| self.bf[i].id).collect();
            }
        }
        // still lethal: chump the biggest with the cheapest
        if incoming >= life {
            for &k in &order {
                if incoming < life || !blocks[k].2.is_empty() || one && blocks.iter().any(|b| !b.2.is_empty()) { continue }
                let a = &self.bf[self.idx(blocks[k].0).unwrap()];
                let need = if a.kw & THREE_BLOCKERS != 0 { 3 } else if a.kw & MENACE != 0 { 2 } else { 1 };
                if need >= 2 && (one || a.kw & ONE_BLOCKER != 0) { continue }
                let mut can: Vec<usize> = free.iter().copied().filter(|&b| self.may_block(&self.bf[b], a)).collect();
                can.sort_by(|&x, &y| stake(x).total_cmp(&stake(y)));
                if can.len() < need { continue }
                can.truncate(need);
                incoming -= if a.kw & TRAMPLE != 0 { can.iter().map(|&b| self.bf[b].t).sum::<i32>().min(hurts(a)) } else { hurts(a) };
                free.retain(|x| !can.contains(x));
                blocks[k].2 = can.iter().map(|&i| self.bf[i].id).collect();
            }
        }
        if incoming >= life && !one {
            // what a pair is worth besides the damage it keeps off
            let pair = |a: &Perm, ai: usize, b: usize| {
                let m = &self.bf[b];
                (if kills(m, a) { 0.8 * stake(ai) } else { 0.0 }) - if kills(a, m) || kills(m, a) && spite(a, m) || ring(a, 3) { stake(b) + 0.3 } else { 0.0 }
            };
            let real = self.pl[q as usize].life;
            if [life, real].into_iter().any(|l| (l == life || incoming >= l) && self.last_stand(q, blocks, &order, l, &hurts, &over, &stake, &pair)) { return self.forced_blocks(q, blocks) }
        }
        if incoming >= life && !free.is_empty() && !one { self.pile_up(q, blocks, &order, free, &stake) }
        self.forced_blocks(q, blocks);
    }
    /// Dead with these blocks: then only the damage counts. One blocker (as many as it takes) for each of the attackers that hurt most, as far as they can be
    /// matched, and only if that saves the player; what the blocks cost and kill decides among those that do.
    #[allow(clippy::too_many_arguments)]
    fn last_stand(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)], order: &[usize], life: i32, hurts: &dyn Fn(&Perm) -> i32, over: &dyn Fn(&Perm, i32) -> i32,
        stake: &dyn Fn(usize) -> f32, pair: &dyn Fn(&Perm, usize, usize) -> f32) -> bool {
        let mut own: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.can_block(&self.bf[i], 0)).collect();
        own.sort_by(|&a, &b| stake(a).total_cmp(&stake(b)));
        // the attackers, what they do unblocked, how many blockers it takes, and who can be one
        struct Foe { k: usize, i: usize, hit: i32, need: usize, can: Vec<usize> }
        let mut foes: Vec<Foe> = order.iter().filter_map(|&k| {
            let i = self.idx(blocks[k].0)?;
            let a = &self.bf[i];
            let need = if a.kw & THREE_BLOCKERS != 0 { 3 } else if a.kw & MENACE != 0 { 2 } else { 1 };
            let can = if need > 1 && a.kw & ONE_BLOCKER != 0 { vec![] } else { (0..own.len()).filter(|&b| self.may_block(&self.bf[own[b]], a)).collect() };
            Some(Foe { k, i, hit: hurts(a), need, can })
        }).filter(|f| f.hit > 0).collect();
        let off = |f: &Foe, by: &[usize]| if by.len() < f.need { 0 } else { f.hit - over(&self.bf[f.i], by.iter().map(|&b| self.bf[own[b]].t - self.bf[own[b]].dmg).sum()) };
        for f in &mut foes { if self.bf[f.i].kw & TRAMPLE != 0 { f.can.sort_by_key(|&b| Reverse(self.bf[own[b]].t)) } }
        let most = |f: &Foe| if f.can.len() < f.need { 0 } else if self.bf[f.i].kw & TRAMPLE == 0 { f.hit } else { off(f, &f.can[..f.need]) };
        let total: i32 = foes.iter().map(|f| f.hit).sum();
        if total - foes.iter().map(most).sum::<i32>() >= life { return false }
        foes.sort_by_key(|f| (Reverse(most(f)), f.need));
        // who blocks what: each attacker in turn, moving the others' blockers if need be
        fn seat(f: usize, foes: &[Foe], at: &mut [Option<usize>], seen: &mut [bool]) -> bool {
            for &b in &foes[f].can {
                if seen[b] || at[b] == Some(f) { continue }
                seen[b] = true;
                if at[b].is_none_or(|g| seat(g, foes, at, seen)) { at[b] = Some(f); return true }
            }
            false
        }
        let mut at: Vec<Option<usize>> = vec![None; own.len()];
        for f in 0..foes.len() {
            if most(&foes[f]) <= 0 { continue }
            let was = at.clone();
            if !(0..foes[f].need).all(|_| seat(f, &foes, &mut at, &mut vec![false; own.len()])) { at = was }
        }
        let by = |at: &[Option<usize>], f: usize| -> Vec<usize> { (0..at.len()).filter(|&b| at[b] == Some(f)).collect() };
        let left = |at: &[Option<usize>]| total - (0..foes.len()).map(|f| off(&foes[f], &by(at, f))).sum::<i32>();
        if left(&at) >= life { return false }
        // (life left counts too, a little)
        let worth = |at: &[Option<usize>]| {
            let n = left(at);
            if n >= life { return f32::MIN }
            life_value(life - n) + (0..own.len()).filter_map(|b| at[b].map(|f| pair(&self.bf[foes[f].i], foes[f].i, own[b]))).sum::<f32>()
        };
        let mut now = worth(&at);
        for _ in 0..if own.len() * foes.len() <= 150 { 12 } else { 0 } {
            let mut best: Option<(f32, Vec<Option<usize>>)> = None;
            let mut look = |to: Vec<Option<usize>>| {
                if (0..foes.len()).any(|f| { let n = by(&to, f).len(); n != 0 && n != foes[f].need }) { return }
                let v = worth(&to);
                if v > best.as_ref().map_or(now, |b| b.0) + 0.01 { best = Some((v, to)) }
            };
            for b in 0..own.len() {
                for f in (0..foes.len()).map(Some).chain([None]) {
                    if at[b] == f || f.is_some_and(|f| !foes[f].can.contains(&b)) { continue }
                    let mut to = at.clone();
                    to[b] = f;
                    look(to.clone());
                    // it takes the place of another one, which goes where this one was or home
                    for c in 0..own.len() {
                        if c == b || f.is_none() || at[c] != f { continue }
                        let mut to = to.clone();
                        to[c] = None;
                        look(to.clone());
                        if let Some(g) = at[b].filter(|&g| foes[g].can.contains(&c)) { to[c] = Some(g); look(to) }
                    }
                }
            }
            let Some((v, to)) = best else { break };
            (now, at) = (v, to);
        }
        for b in blocks.iter_mut().filter(|b| b.1 == q) { b.2.clear() }
        for f in 0..foes.len() { blocks[foes[f].k].2 = by(&at, f).into_iter().map(|b| self.bf[own[b]].id).collect() }
        true
    }
    /// Still dead, and it tramples: more blockers in front of it, the cheapest first, if that saves the player.
    fn pile_up(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)], order: &[usize], mut free: Vec<usize>, stake: &dyn Fn(usize) -> f32) {
        let life = self.pl[q as usize].life;
        free.sort_by(|&x, &y| stake(x).total_cmp(&stake(y)).then(x.cmp(&y)));
        let mut more: Vec<(usize, u32)> = vec![];
        for &k in order {
            let a = &self.bf[self.idx(blocks[k].0).unwrap()];
            if a.kw & TRAMPLE == 0 || a.kw & ONE_BLOCKER != 0 || blocks[k].2.is_empty() { continue }
            free.retain(|&b| {
                if !self.may_block(&self.bf[b], a) || self.worst_case(q, blocks, false) < life { return true }
                blocks[k].2.push(self.bf[b].id);
                more.push((k, self.bf[b].id));
                false
            });
        }
        let safe = |blocks: &[(u32, u8, Vec<u32>)]| self.worst_case(q, blocks, false) < life;
        let saved = safe(blocks);
        for (k, id) in more.into_iter().rev() {
            // (not needed after all, or not enough)
            let at = blocks[k].2.iter().rposition(|&x| x == id).unwrap();
            blocks[k].2.remove(at);
            if saved && !safe(blocks) { blocks[k].2.insert(at, id) }
        }
    }
    /// Creatures that block if able, each where it costs least.
    pub fn forced_blocks(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        for m in self.bf.iter().filter(|m| m.kw & MUST_BLOCK != 0 && m.ctrl == q && self.can_block(m, 0)) {
            if blocks.iter().any(|b| b.2.contains(&m.id)) || self.one_fighter() && blocks.iter().any(|b| !b.2.is_empty()) { continue }
            let best = blocks.iter_mut().filter(|b| b.1 == q).filter_map(|b| {
                let a = &self.bf[self.idx(b.0)?];
                let full = a.kw & ONE_BLOCKER != 0 && !b.2.is_empty() || a.kw & MENACE != 0 && b.2.is_empty();
                (!full && self.can_block(m, a.kw) && !self.too_big(m, a)).then_some(((a.p >= m.t, a.kw & DEATHTOUCH != 0, m.p < a.t, -a.p), b))
            }).min_by_key(|x| x.0);
            if let Some((_, b)) = best { b.2.push(m.id) }
        }
        // --- names3
        if self.any.named { self.compel(q, blocks) }
        if self.any.alena { self.lured(q, blocks) }
        // --- xyris
        self.lured_blocks(q, blocks);
    }
    /// Attackers that must be blocked if able: by the creature that is missed least, even one that would rather block another.
    fn lured(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        for k in 0..blocks.len() {
            let Some(ai) = self.idx(blocks[k].0) else { continue };
            let a = &self.bf[ai];
            if a.kw & LURES == 0 || blocks[k].1 != q || !blocks[k].2.is_empty() || self.one_fighter() && blocks.iter().any(|b| !b.2.is_empty()) { continue }
            let need = if a.kw & THREE_BLOCKERS != 0 { 3 } else if a.kw & MENACE != 0 { 2 } else { 1 };
            let busy = |id: u32| blocks.iter().any(|b| b.2.contains(&id));
            let stuck = |id: u32| blocks.iter().any(|b| b.2.contains(&id) && self.idx(b.0).is_some_and(|i| self.bf[i].kw & (LURES | LURE) != 0));
            let mut can: Vec<(bool, f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.may_block(&self.bf[i], a) && !stuck(self.bf[i].id)).map(|i| {
                let m = &self.bf[i];
                let dies = m.kw & INDESTRUCTIBLE == 0 && (a.p >= m.t - m.dmg || a.kw & DEATHTOUCH != 0);
                (busy(m.id), if dies { self.creature_value(i) } else { 0.0 }, m.id)
            }).collect();
            if can.len() < need { continue }
            can.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            for x in can.into_iter().take(need) {
                for b in blocks.iter_mut() { b.2.retain(|&id| id != x.2) }
                blocks[k].2.push(x.2);
            }
        }
    }
    /// During combat, before blocks (None) or after: q may use instants, flash creatures and firebreathing. Each is
    /// judged by how the combat then ends.
    /// The rest of this combat on a copy, with these blocks or (before blocks) the ones the defenders choose.
    pub fn fight_on(&mut self, blocks: Option<&[(u32, u8, Vec<u32>)]>) {
        let b = match blocks {
            Some(b) => b.to_vec(),
            None => {
                let mut b: Vec<(u32, u8, Vec<u32>)> = self.bf.iter().filter_map(|m| m.attacking.filter(|&o| self.pl[o as usize].alive).map(|o| (m.id, o, vec![]))).collect();
                for o in self.opps(self.active) { self.choose_blocks(o, &mut b) }
                b
            }
        };
        self.combat_damage(&b);
    }
    pub fn combat_window(&mut self, q: u8, blocks: Option<&[(u32, u8, Vec<u32>)]>) {
        if self.is_human(q) { return self.human_tricks(q, blocks) }
        let p = self.active;
        // --- vren
        if self.any.vren && q != p { if let Some(a) = self.dress_in_fight(q, blocks) { say!(self, " {} during combat:", self.name(q)); self.act(q, a) } }
        for _ in 0..40 {
            if self.bf.len() > MOB { return }
            if self.depth > 0 || self.over || !self.pl[q as usize].alive || !self.bf.iter().any(|m| m.attacking.is_some()) { return }
            let mut v = self.tricks(q, blocks);
            // before blocks it is too early for tricks
            if blocks.is_none() { v.retain(|&a| !matches!(a, Action::Cast(f, x) if x == HALF || self.from_card(q, f).is_some_and(|c| self.def(c).r.trick))) }
            if self.any.aims { v.retain(|&a| !self.too_early(q, a, blocks)) }
            // --- vren
            if self.any.vren && q == p { v.retain(|&a| !self.tribute_waits(q, a)) }
            if let Some(c) = self.awaits.filter(|c| q == p && self.pl[p as usize].hand.contains(c)) {
                let pays = |g: &Game| { let k = g.spell_cost(p, c, From::Hand(0), 0); g.can_pay(p, &k, Some(&g.card_view(c, p)), 0) };
                if pays(self) { v.retain(|&a| { let mut g = self.probe(); g.act(p, a); g.over || pays(&g) }) }
            }
            if let Some(b) = self.awaits_use.filter(|_| q == p) {
                let can = |g: &Game| { let mut g = g.probe(); g.phase = Phase::Main2; g.legal(p, b) };
                if can(self) { v.retain(|&a| { let mut g = self.probe(); g.act(p, a); g.over || can(&g) }) }
            }
            // (what takes one's own attackers away can wait until they have dealt their damage)
            if q == p { v.retain(|&a| !matches!(a, Action::Ability(id, k, _) if self.sweeps_by(id, k))) }
            if v.is_empty() { return }
            let (base, r) = self.all_tricks(q, blocks, v);
            let best = top_one(&r);
            if blocks.is_some() && base < -9e5 && best.0 < -9e5 {
                // nothing left to lose
                let w = self.weights(q);
                if let Some(at) = self.volley(q, base, &|g| { g.fight_on(blocks); g.score(q, &w) }) {
                    say!(self, " {} during combat:", self.name(q));
                    self.fire(q, &at);
                    return;
                }
            }
            let a = self.second_trick(q, &r, base, if best.0 <= base + EPS { Action::Pass } else { best.1 }, blocks);
            if a == Action::Pass { return }
            if q != p { say!(self, " {} during combat:", self.name(q)) }
            self.fighting = Some(blocks.map(|b| b.to_vec()));
            self.act(q, a);
            self.fighting = None;
        }
    }
    /// Everything q can do at instant speed in this fight.
    pub(crate) fn tricks(&self, q: u8, blocks: Option<&[(u32, u8, Vec<u32>)]>) -> Vec<Action> {
        let p = self.active;
        let mut v = self.actions(q, true);
        if blocks.is_some() {
            for m in self.bf.iter().filter(|m| m.ctrl == q) {
                for (k, a) in self.acts(m).iter().enumerate() {
                    let a_ = Action::Ability(m.id, k as u8, 0);
                    if a.combat && self.legal(q, a_) { v.push(a_) }
                }
            }
        }
        // (evasion, or a flying creature that can block one)
        if blocks.is_none() {
            for m in self.bf.iter().filter(|m| m.ctrl == q && if q == p { m.attacking.is_some() } else { m.types & CREATURE != 0 && !m.tapped }) {
                for (k, a) in self.acts(m).iter().enumerate().filter(|x| x.1.before) {
                    let a_ = Action::Ability(m.id, k as u8, 0);
                    if a.sac_f.is_none() && a.cost.x == 0 && a.fx.iter().any(|f| matches!(f, Fx::Pump { kw, .. } if kw.0 & !m.kw & if q == p { u64::MAX } else { FLYING | REACH | SHADOW } != 0)) && self.legal(q, a_) { v.push(a_) }
                }
            }
        }
        if q == p && blocks.is_some() {
            v.extend((0..self.pl[q as usize].hand.len()).map(|k| Action::Cast(From::Hand(k), SNEAK)).filter(|&a| self.legal(q, a)));
            // --- staples
            if self.any.leaders || self.any.late { v.extend([From::Cmd, From::Partner].map(|f| Action::Cast(f, SNEAK)).into_iter().filter(|&a| a.cast().is_some_and(|(f, _)| self.from_card(q, f).is_some()) && self.legal(q, a))) }
        }
        if let Some(b) = blocks {
            // a creature in the fight that is worth saving
            let h = self.protectors(q);
            if !h.is_empty() {
                // (one that comes to no harm needs nothing)
                let after = if !self.is_human(q) { let mut g = self.probe(); g.fight_on(blocks); Some(g) } else { None };
                let mut own: Vec<(f32, u32)> = self.bf.iter().enumerate().filter(|(_, m)| m.ctrl == q && after.as_ref().is_none_or(|g| g.idx(m.id).is_none() || g.over) && b.iter().any(|x| x.2.contains(&m.id) || x.0 == m.id && !x.2.is_empty()))
                    .map(|(i, m)| (-self.creature_value(i), m.id)).collect();
                own.sort_by(|a, b| a.0.total_cmp(&b.0));
                for k in h.into_iter().filter(|&k| self.def(self.pl[q as usize].hand[k]).r.protect_f.is_none() && self.def(self.pl[q as usize].hand[k]).r.veil.is_empty()) { v.extend(own.iter().take(4).map(|o| Action::Protect(k, o.1))) }
            }
        }
        v
    }
    /// The one after which the fight goes best, if one is better than none.
    pub(crate) fn best_trick(&self, q: u8, blocks: Option<&[(u32, u8, Vec<u32>)]>, v: Vec<Action>) -> Option<Action> {
        if v.is_empty() { return None }
        let (base, best) = self.weighed_tricks(q, blocks, v);
        (best.0 > base + EPS && best.1 != Action::Pass).then_some(best.1)
    }
    /// How the fight goes without any of them, and with the best.
    fn weighed_tricks(&self, q: u8, blocks: Option<&[(u32, u8, Vec<u32>)]>, v: Vec<Action>) -> (f32, (f32, Action)) {
        let (base, r) = self.all_tricks(q, blocks, v);
        (base, top_one(&r))
    }
    fn all_tricks(&self, q: u8, blocks: Option<&[(u32, u8, Vec<u32>)]>, v: Vec<Action>) -> (f32, Vec<(f32, Action)>) {
        let p = self.active;
        let w = self.weights(q);
        let extra = q == p && v.iter().any(|&a| self.adds_combat(q, a));
        // a sorcery that adds a combat waits in hand: what its mana does now is weighed against that
        let next = !extra && q == p && self.depth == 0 && !self.playout && self.pays_combat(q);
        // how the fight goes without a trick: what it changes for q, who is left
        let alive = |g: &Game| g.pl.iter().filter(|o| o.alive).count();
        let plain = std::cell::OnceCell::new();
        let fight = || *plain.get_or_init(|| { let mut g = self.probe(); g.fight_on(blocks); (g.score(q, &w) - self.score(q, &w), alive(&g), g.pl[q as usize].alive) });
        // (what fights for q this turn only is better removed after it has fought, if that is still possible then)
        let lent = if q == p && self.depth == 0 { self.borrowed(q) } else { vec![] };
        // (the cards that wait for it, and how the position is with them used then)
        let kept = std::cell::RefCell::new(Vec::<(CardId, f32)>::new());
        let card = |a: Action| a.cast().and_then(|(f, _)| self.from_card(q, f));
        let after = |a: Action| {
            let mut g = self.probe();
            g.act(q, a);
            if g.over { return g.score(q, &w) }
            if a != Action::Pass && lent.iter().any(|&id| self.spent(&g, id, &lent)) {
                let mut h = self.probe();
                h.fight_on(blocks);
                let fought = h.score(q, &w);
                if h.over || !h.pl[q as usize].alive { return fought }
                h.end_combat();
                h.phase = Phase::Main2;
                if h.legal(q, a) { h.act(q, a) }
                h.phase = self.phase;
                if h.over || h.score(q, &w) > fought + EPS && { g.fight_on(blocks); h.score(q, &w) >= g.score(q, &w) - EPS } {
                    if let Some(c) = card(a) { kept.borrow_mut().push((c, h.score(q, &w))) }
                    return self.score(q, &w) + fight().0 - 1.0
                }
                g = self.probe();
                g.act(q, a);
            }
            // cheap removal on a mana creature: only if the fight goes much better for it (`removal_for_mana`)
            let small = self.takes_mana(q, a, &g).then(|| g.score(q, &w));
            g.fight_on(blocks);
            if let Some(now) = small {
                let (by, left, lives) = fight();
                let saves = g.pl[q as usize].alive && !lives;
                let kills = g.pl[q as usize].alive && alive(&g) < left;
                if !saves && !kills && g.score(q, &w) - now <= by + OPENS { return self.score(q, &w) + by - 20.0 }
            }
            if self.any.aims && !g.over { return self.with_loan(q, a, &g, g.score(q, &w), &w) }
            if next && !g.over && g.pl[q as usize].alive && g.bf.len() <= BIG {
                g.end_combat();
                g.phase = Phase::Main2;
                return g.score(q, &w) + g.extra_gain(q, &w);
            }
            if extra && !g.over {
                g.end_combat();
                g.coming();
                return g.score(q, &w) + g.prospects(q);
            }
            g.score(q, &w)
        };
        let base = after(Action::Pass);
        // an Aura that can wait: only what casting it before the damage adds
        let early = |a: Action| match self.patience(q, a) {
            Some(least) => {
                let mut g = self.probe();
                g.fight_on(blocks);
                if !g.over && g.legal(q, a) { g.act(q, a) }
                after(a) - g.score(q, &w) - least + base
            }
            None => after(a),
        };
        let mut r: Vec<(f32, Action)> = v.into_iter().map(|a| (early(a), a)).collect();
        // ... so it isn't spent on something less now
        for x in &mut r { if card(x.1).is_some_and(|c| kept.borrow().iter().any(|k| k.0 == c && k.1 + EPS >= x.0)) { x.0 = x.0.min(base - 1.0) } }
        // --- vren (one that can come at the end of the turn as well: only for what it does in this fight)
        for x in &mut r { if self.lurks(q, x.1) { x.0 = if q == p { base } else { self.ambushes(q, x.1, x.0, base, blocks, &w) } } }
        self.save_for_end_step(q, &mut r, base + EPS);
        (base, r)
    }

    // ---- Monte Carlo
    /// A copy for a playout: what p can't see is reshuffled.
    pub fn determinized(&self, p: u8, seed: u64) -> Game {
        let mut g = self.shallow();
        g.mc = None;
        g.hidden = true;
        g.playout = true;
        g.rng = Rng(seed);
        for q in self.opps(p) {
            // (everybody saw a commander go to hand)
            let d = self.deck(q);
            let q = &mut g.pl[q as usize];
            q.known_top = false;
            q.stacked.clear();
            let (seen, hand) = std::mem::take(&mut q.hand).into_iter().partition::<Vec<CardId>, _>(|&c| self.astray && d.leads(c));
            q.hand = hand;
            let n = q.hand.len();
            q.library.append(&mut q.hand);
            for _ in 0..n {
                let k = g.rng.below(q.library.len());
                let c = q.library.swap_remove(k);
                q.hand.push(c);
            }
            q.hand.extend(seen);
        }
        g
    }
    /// p's share of the position: 1 for a win, 0 when out.
    pub(crate) fn outcome(&self, p: u8) -> f32 {
        if !self.pl[p as usize].alive { return 0.0 }
        if self.over { return 1.0 }
        let f = |q: u8| (self.own(q) - self.danger(q)).max(1.0).powi(2);
        f(p) / (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).map(f).sum::<f32>()
    }
    pub fn playout(mut self, p: u8, rounds: u32) -> f32 {
        let end = self.turn + rounds * self.pl.iter().filter(|q| q.alive).count() as u32;
        self.finish_turn();
        while !self.over && self.pl[p as usize].alive && self.turn < end {
            self.begin_turn();
            self.finish_turn();
        }
        self.outcome(p)
    }
    /// The option with the best mean outcome; every option meets the same hidden cards.
    fn mc_best(&mut self, p: u8, n: usize, mc: Mc, start: impl Fn(&mut Game, usize)) -> usize {
        if n == 1 || self.halted() { return 0 }
        let seed = self.rng.next();
        if let Some(t) = &mut self.tape {
            if let Some(&(_, k)) = t.done.get(t.at) {
                t.at += 1;
                return (k as usize).min(n - 1);
            }
            if t.left == 0 {
                self.halt(crate::human::Ask::Think);
                return 0;
            }
            t.left -= 1;
        }
        let mut sum = vec![0.0f64; n];
        let mut live = vec![true; n];
        for r in 0..mc.rollouts {
            for k in 0..n {
                if !live[k] { continue }
                let mut g = self.determinized(p, seed.wrapping_add(r as u64 * 0x9E37));
                start(&mut g, k);
                sum[k] += g.playout(p, mc.rounds) as f64;
            }
            // drop what is clearly behind
            if r % 16 == 15 {
                let top = (0..n).filter(|&k| live[k]).map(|k| sum[k]).fold(f64::MIN, f64::max) / (r + 1) as f64;
                for k in 0..n {
                    if live[k] && top - sum[k] / (r + 1) as f64 > 0.6 / ((r + 1) as f64).sqrt() { live[k] = false }
                }
                if live.iter().filter(|&&x| x).count() == 1 { break }
            }
        }
        // ties go to the default pilot's order
        let b = (0..n).filter(|&k| live[k]).fold(None, |b: Option<usize>, k| match b { Some(j) if sum[j] >= sum[k] => Some(j), _ => Some(k) });
        let b = b.unwrap();
        let moves = self.human.as_ref().map_or(0, |h| h.next);
        if let Some(t) = &mut self.tape {
            t.done.push((moves, b as u8));
            t.at += 1;
        }
        b
    }
    fn mc_main(&mut self, p: u8, r: &[(f32, Action)], mc: Mc) -> Action {
        let mut opts: Vec<Action> = r.iter().filter(|x| x.0 > -4.0).take(mc.top - 1).map(|x| x.1).collect();
        let at = r.iter().take(opts.len()).filter(|x| x.0 > EPS).count();
        opts.insert(at, Action::Pass);
        let o = opts.clone();
        let k = self.mc_best(p, opts.len(), mc, move |g, k| {
            if o[k] == Action::Pass { g.passed = true }
            else { g.act(p, o[k]) }
        });
        if k != 0 { say!(self, "  [MC prefers {} over {}]", self.show(p, opts[k]), self.show(p, opts[0])) }
        opts[k]
    }
    fn mc_attack(&mut self, p: u8, mut r: Vec<(f32, Vec<(u32, u8)>)>, mc: Mc) -> Vec<(u32, u8)> {
        // (some creatures have to attack: then staying at home is no option)
        if let Some(none) = r.iter().position(|x| x.1.is_empty()).filter(|&k| k >= mc.top) { r.swap(none, mc.top - 1) }
        r.truncate(mc.top);
        let o: Vec<Vec<(u32, u8)>> = r.iter().map(|x| x.1.clone()).collect();
        let k = self.mc_best(p, r.len(), mc, move |g, k| {
            g.combats(Some(o[k].clone()));
            g.passed = true;
        });
        if k != 0 { say!(self, "  [MC changes the attack]") }
        r.swap_remove(k).1
    }
    pub(crate) fn show(&self, p: u8, a: Action) -> String {
        let n = |id: u32| self.idx(id).map_or("?", |i| self.def(self.bf[i].card).name.as_str());
        match a {
            Action::Pass => "passing".into(),
            Action::Combo(k) => self.db.combos[k].name.clone(),
            Action::Loop => "the loop".into(),
            Action::Crew(id) => format!("crewing {}", n(id)),
            Action::Swift => "the commander, with haste".into(),
            Action::HandAbilityX(h, _, x) => format!("{} from hand (X={x})", self.def(self.pl[p as usize].hand[h]).name),
            Action::Protect(h, id) => format!("{} on {}", self.def(self.pl[p as usize].hand[h]).name, n(id)),
            Action::At(f, _, t) => format!("{} on {}", self.from_card(p, f).map_or("?", |c| self.def(c).name.as_str()), if t & PLAYER != 0 { "a player" } else { n(t) }),
            Action::Hasten(_, id) => format!("{} for a time counter", n(id)),
            Action::Land(f) | Action::Cast(f, _) => self.from_card(p, f).map_or("?".into(), |c| self.def(c).name.clone()),
            Action::GyAbility(g, _) => format!("{} from the graveyard", self.def(self.pl[p as usize].gy[g]).name),
            Action::Ability(id, _, _) => format!("{}'s ability", n(id)),
            Action::HandAbility(h, _) => format!("{} from hand", self.def(self.pl[p as usize].hand[h]).name),
            Action::Equip(e, 0) => format!("unattaching {}", n(e)),
            Action::Equip(e, t) => format!("{} on {}", n(e), n(t)),
            Action::Cycle(h) => format!("cycling {}", self.def(self.pl[p as usize].hand[h]).name),
        }
    }
    /// Lands, cheap spells and cheap mana sources in a hand.
    pub fn hand_kind(&self, hand: &[CardId]) -> (usize, usize, usize) {
        hand.iter().fold((0, 0, 0), |(l, c, r), &x| {
            let d = self.def(x);
            if d.r.barren { (l, c, r) } else if d.types & LAND != 0 || d.back.is_some() { (l + 1, c, r) } else if d.mv > 3 || d.r.filler { (l, c, r) } else if !d.r.mana.is_empty() { (l, c, r + 1) } else { (l, c + 1, r) }
        })
    }
    /// The card to put on the bottom when keeping `size` cards.
    pub(crate) fn bottom_card(&self, p: u8, size: usize) -> usize {
        let h = &self.pl[p as usize].hand;
        let hands = self.db.decks[self.pl[p as usize].deck as usize].hands.as_ref();
        let lands = self.hand_kind(h).0;
        let v = |k: usize| {
            let d = self.def(h[k]);
            // (what only stands in for a card goes before every spell, but after a land too many)
            let mv = if d.r.filler { 0.9 } else { 0.01 * d.mv as f32 };
            if self.stashed(p, h[k]) { return 5.0 + mv }
            match hands {
                Some(t) => {
                    let mut r = h.clone();
                    r.remove(k);
                    t.of(size, self.hand_kind(&r)) + mv
                }
                None => if d.types & LAND == 0 { mv } else if lands > 3 { 1.0 } else { -1.0 },
            }
        };
        (0..h.len()).max_by(|&a, &b| v(a).total_cmp(&v(b))).unwrap()
    }
    /// Takes the cards for the bottom out of a hand that is kept at this size.
    pub(crate) fn put_under(&mut self, p: u8, size: usize) -> Vec<CardId> {
        let mut under = vec![];
        while self.pl[p as usize].hand.len() > size {
            let i = if self.pl[p as usize].mull == Mull::Count { self.worst_card(p).unwrap() } else { self.bottom_card(p, size) };
            under.push(self.pl[p as usize].hand.remove(i));
        }
        under
    }
    /// Is the hand good enough after k mulligans? `first`: its seven cards.
    pub(crate) fn good_hand(&self, p: u8, k: usize, size: usize, first: &[CardId]) -> bool {
        let q = &self.pl[p as usize];
        k >= 3 || match (q.mull, self.db.decks[q.deck as usize].hands.as_ref()) {
            (Mull::Force(_), _) => true,
            (Mull::Table, Some(t)) => t.of(size, self.hand_kind(&q.hand)) >= t.next[k],
            _ => {
                let (lands, cheap, ramp) = self.hand_kind(first);
                let big = || first.iter().filter(|&&c| self.stashed(p, c)).count();
                ((3..=5).contains(&lands) || (lands == 2 && cheap + ramp >= 3)) && !(k == 0 && big() > self.deck(p).stash_max)
            }
        }
    }
    /// Opening hands. The first mulligan is free, each further one costs a card (it goes to the bottom).
    pub fn mulligans(&mut self) {
        for p in 0..self.pl.len() as u8 {
            // each player's own random numbers, so that one mulligan doesn't change the other hands
            let mut rng = Rng(self.rng.next());
            let mull = self.pl[p as usize].mull;
            if self.is_human(p) && !self.over { self.human_mulligan(p, &mut rng); continue }
            for k in 0..4 {
                let q = &mut self.pl[p as usize];
                q.library.append(&mut q.hand);
                rng.shuffle(&mut q.library);
                q.hand = q.library.split_off(q.library.len() - 7);
                let size = if let Mull::Force(n) = mull { n as usize } else { 7 - (k as usize).saturating_sub(1) };
                let first = self.pl[p as usize].hand.clone();
                let mut under = self.put_under(p, size);
                let keep = self.good_hand(p, k as usize, size, &first);
                let q = &mut self.pl[p as usize];
                if keep {
                    for c in under { q.library.insert(0, c) }
                    if k > 0 { say!(self, "{} mulligans {k}x", self.name(p)) }
                    break;
                }
                q.hand.append(&mut under);
            }
        }
    }

    // --- lightpaws
    /// An Aura that a Light-Paws of p's would answer to?
    fn awaited(&self, p: u8, c: CardId) -> bool {
        self.any.voltron && self.def(c).r.equip.as_ref().is_some_and(|q| q.aura.is_some()) && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.voltron)
    }
    /// Would returning this Aura to hand and casting it again find another one?
    fn search_again(&self, p: u8, card: CardId) -> bool {
        if self.active != p || !self.may_cast(p, card, None) { return false }
        let Some(i) = self.bf.iter().position(|m| m.ctrl == p && !m.blank && self.def(m.card).r.voltron) else { return false };
        let again = self.spell_cost(p, card, From::Hand(0), 0).mv();
        self.mana_available(p) > again && !self.fetchable(p, i, self.def(card).mv).is_empty()
    }
    /// What an Aura in hand is worth with Light-Paws there and the mana for it: Flickering Ward is there to be cast again.
    /// (and gives back the protection that went with it).
    fn aura_later(&self, p: u8, c: CardId) -> f32 {
        let d = self.def(c);
        0.8 * d.mv as f32 + if d.r.act.iter().any(|a| a.bounce) { 3.0 + self.seeker(p).map_or(0.0, |i| 0.25 * self.creature_value(i)) } else { 0.0 }
    }
    /// What an Aura for one of p's own creatures looks at.
    pub fn aura_worth(&self, i: usize) -> f32 {
        self.creature_value(i) + if self.def(self.bf[i].card).r.voltron && !self.bf[i].blank { 8.0 } else { 0.0 }
    }
    /// `pick_aura_target` with everything an Aura can be.
    fn aura_target(&self, p: u8, q: &Equip, id: u32) -> Option<usize> {
        let _ = id;
        let w = self.weights(p);
        let all = |ok: &dyn Fn(usize) -> bool| -> Vec<usize> { (0..self.bf.len()).filter(|&i| ok(i) && self.wearable(q, i, p) && self.targetable_as(i, p, None)).collect() };
        let theirs = |i: usize| w[self.side(i) as usize] + 0.15;
        let best = |v: Vec<usize>, f: &dyn Fn(usize) -> f32| v.into_iter().map(|i| (i, f(i))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        // --- late
        if q.land && q.harm { return best(all(&|i| self.side(i) != p), &|i| theirs(i) * self.perm_value(i)) }
        if q.land { return all(&|i| self.bf[i].ctrl == p).into_iter().next() }
        if q.moon || q.gild { return best(all(&|i| self.side(i) != p), &|i| theirs(i) * (self.perm_value(i) - if q.moon { 2.0 } else { 1.0 })) }
        if q.pariah {
            // on something that survives it, or that someone else loses
            return best(all(&|i| self.side(i) != p || q.mine || self.bf[i].kw & (INDESTRUCTIBLE | PRO_CREATURES) != 0), &|i| if self.side(i) == p { if self.bf[i].kw & (INDESTRUCTIBLE | PRO_CREATURES) != 0 { 9.0 } else { 0.1 * self.bf[i].t as f32 } } else { theirs(i) * self.creature_value(i) + 0.3 * self.bf[i].t as f32 + if self.bf[i].kw & INDESTRUCTIBLE != 0 { 9.0 } else { 0.0 } });
        }
        if let Some(b) = q.base.filter(|_| q.blank) {
            let b = b[0] as f32 + 0.4 * b[1] as f32 + if q.kw.0 & INDESTRUCTIBLE != 0 { 2.0 } else { 0.0 };
            return best(all(&|i| self.bf[i].types & CREATURE != 0), &|i| { let less = self.creature_value(i) - b; if self.side(i) == p { -less } else { theirs(i) * less + if q.kw.0 & INDESTRUCTIBLE != 0 && self.bf.iter().any(|a| a.attached == self.bf[i].id && a.ctrl == p && self.def(a.card).r.equip.as_ref().is_some_and(|e| e.pariah)) { 9.0 } else { 0.0 } } });
        }
        let help = !q.harm && (q.helps || q.mine || q.kw.0 != 0 || q.guards != 0 || q.prot_choice || !matches!((&q.p, &q.t), (Num::Lit(n), Num::Lit(k)) if *n <= 0 && *k <= 0));
        best(all(&|i| self.bf[i].types & CREATURE != 0 && (self.side(i) == p) == help), &|i| if help { self.aura_worth(i) - if q.real && self.view(i).token { 5.0 } else { 0.0 } } else { theirs(i) * self.creature_value(i) + if self.bf[i].attacking == Some(p) { hits_for(&self.bf[i]).max(0) as f32 } else { 0.0 } })
    }
    /// Protection from colours for creature i with power p: which opponents' creatures can't block it and which decks lack removal for it.
    fn guard_value(&self, i: usize, p: f32) -> f32 {
        let (m, opps) = (&self.bf[i], self.opps(self.bf[i].ctrl));
        let mut v = 0.0;
        for &q in &opps {
            let k = self.deck(q).colors;
            if k == 0 { continue }
            v += 1.6 * (k & m.aprot).count_ones() as f32 / k.count_ones() as f32;
            let (mut all, mut out) = (0, 0);
            for b in self.bf.iter().filter(|b| b.ctrl == q && b.types & CREATURE != 0) {
                all += 1;
                out += (self.def(b.card).colors & m.aprot != 0) as i32;
            }
            if all > 0 { v += 0.4 * p * out as f32 / all as f32 }
        }
        v / opps.len().max(1) as f32
    }
    /// A player's life, less if a commander that kills by itself has already hit them.
    pub(crate) fn life_left(&self, p: u8) -> i32 {
        let q = &self.pl[p as usize];
        (0..self.pl.len()).filter(|&o| self.pl[o].alive && o != p as usize && self.def(self.deck(o as u8).commander).r.voltron).fold(q.life, |l, o| l.min(29 - q.cmd_dmg[o]))
    }
    /// The damage n from creature m, or all of p's life if it is the last of 21 from a commander.
    pub(crate) fn fells(&self, p: u8, m: &Perm, n: i32) -> i32 {
        // poison counters: ten are as good as the whole life
        if m.kw & INFECT != 0 { let (q, k) = (&self.pl[p as usize], (10 - self.pl[p as usize].poison).max(1)); return if n >= k { n.max(q.life) } else { n * q.life.max(1) / k } }
        if !self.is_commander(m) { return n }
        let q = &self.pl[p as usize];
        if n >= 21 - self.led_so_far(p, m) { n.max(q.life) } else { n }
    }
    /// Mother of Runes and the like, ready to save something.
    fn shelters(&self, p: u8) -> f32 {
        let n = self.bf.iter().filter(|m| m.ctrl == p && !m.tapped && !m.blank && self.def(m.card).r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Shelter { .. })))).count();
        if n > 0 && self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).count() > n { 1.2 * n as f32 } else { 0.0 }
    }
    /// `try_each`, and with an attack still to come each option is judged after it.
    #[track_caller]
    pub(crate) fn try_strike(&self, p: u8, n: usize, go: &dyn Fn(&mut Game, usize)) -> usize {
        let strike = self.depth == 0 && self.active == p && self.attack_ahead() && self.phase != Phase::Combat;
        // (a playout for a second opinion attacks by itself)
        let second = self.asks_second(p);
        self.try_each_at(p, n, |g, k| {
            go(g, k);
            g.settle();
            if strike && !(second && g.playout) { g.attack_now() }
        }, std::panic::Location::caller())
    }
}
fn top_one(r: &[(f32, Action)]) -> (f32, Action) { r.iter().copied().max_by(|a, b| a.0.total_cmp(&b.0)).unwrap() }
/// Do these effects count the attacking creatures?
fn counts_attackers(fx: &[Fx]) -> bool {
    fx.iter().any(|f| match f {
        Fx::Token { n: Num::Attackers, .. } | Fx::Draw { n: Num::Attackers, .. } => true,
        Fx::If { then, .. } => counts_attackers(then),
        _ => false,
    })
}

/// What a commander that finds an Aura for each one cast gains in a round.
const AURAS: f32 = 18.0;

// --- names4
/// Each number of counters that an ability with X may take: all of them up to a hundred, beyond that ever larger steps, and the most (half a million loyalty, by a crowd of Doubling Seasons, was a trial for each).
fn counters_to_pay(least: i32, most: i32) -> Vec<i32> {
    let mut v: Vec<i32> = (least..=most.min(100)).collect();
    let mut k = 200;
    while k < most { v.push(k); k = k.saturating_mul(2) }
    if most > 100 { v.push(most) }
    v
}
#[cfg(test)]
#[test]
fn no_trial_for_each_of_a_million_counters() {
    assert_eq!(counters_to_pay(0, 3), vec![0, 1, 2, 3]);
    assert_eq!(counters_to_pay(1, 0), Vec::<i32>::new());
    let v = counters_to_pay(1, i32::MAX);
    assert!(v.len() < 140 && v[0] == 1 && *v.last().unwrap() == i32::MAX);
}
