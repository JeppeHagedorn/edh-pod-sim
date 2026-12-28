//! What the most played cards need: bans on casting, taxes that somebody may pay, mana that costs mana or depends on what else is there, added
//! land types, free spells with a condition, protection for everything at once. What has to be looked for goes by `any.staples`.
//! A child module of game.rs.
use super::*;
use crate::human::{cost_text, or_none, Pick};
use crate::say;

/// What a permanent that phases everything out has to be worth more than another answer to the pilot.
const DEAR: f32 = 4.0;
/// How much more a spell has to cost the pilot before it is answered with a card from hand on top.
const PITCHED: f32 = 2.0;
/// The same for a Pact, which takes most of the next turn's mana.
const OWED: f32 = 5.0;
/// The One Ring kills its player within three rounds.
const DOOMED: f32 = 14.0;
/// A spell from this mana value on is made safe first, if somebody could counter it.
const BIG_SPELL: i32 = 4;
static PERCH: Fx = Fx::Perch;

/// A mana ability that costs mana.
struct Burst {
    i: usize,
    cost: Cost,
    /// colour and how much of it: one of these
    outs: Vec<(usize, i32)>,
    /// only for some spells: what is left over is lost
    only: bool,
}

impl Game {
    // ---- bans
    /// The types of permanents whose abilities p can't activate now (Grand Abolisher).
    pub(crate) fn acts_banned(&self, p: u8) -> u8 {
        let on = self.rare(BANS).any(|m| m.ctrl != p && self.def(m.card).r.bans.iter().any(|b| b.acts && (!b.mine || self.active == m.ctrl)));
        if on { ARTIFACT | CREATURE | ENCHANTMENT } else { 0 }
    }
    /// An opponent keeps p from casting this card. `from`: None is from hand.
    pub(super) fn banned(&self, p: u8, card: CardId, from: Option<Place>) -> bool {
        let fits = |f: &Filter, q: u8| f.0.is_empty() || self.fits(f, &self.card_view(card, p), q, 0);
        self.forbidden.iter().any(|&(q, f)| q != p && fits(f, q))
            || self.rare(BANS).any(|m| m.ctrl != p && self.def(m.card).r.bans.iter().any(|b| (!b.mine || self.active == m.ctrl) && (!b.far || from.is_some()) && fits(&b.f, m.ctrl)))
    }
    /// Is there somebody whose permanent counters what p casts for nothing?
    fn no_free(&self, p: u8) -> bool { self.rare(NO_FREE).any(|m| m.ctrl != p) }
    /// No mana was spent on p's spell, and that is why it is countered (Boromir).
    pub(super) fn freeloads(&mut self, p: u8, card: CardId) -> bool {
        let Some((by, q)) = self.rare(NO_FREE).find(|m| m.ctrl != p).map(|m| (m.card, m.ctrl)) else { return false };
        say!(self, "    {} counters {}: no mana was spent on it", self.def(by).name, self.def(card).name);
        (self.countered_by, self.rebuffed, self.delayed) = (Some((q, false)), false, 0);
        true
    }
    /// A turn of p's begins.
    pub(super) fn staples_turn(&mut self, p: u8) {
        self.forbidden.clear();
        for q in &mut self.pl { q.sure_next = false }
        (self.pl[p as usize].haven, self.pl[p as usize].aegis) = (false, None);
    }

    // ---- mana
    /// The rules of p's permanents by which others can be tapped for mana: whose, what.
    pub(super) fn relics(&self, p: u8) -> Vec<(u32, &'static Filter)> {
        self.rare(TAPS_FOR).filter(|m| m.ctrl == p && m.detained.is_none() && !m.stilled).filter_map(|m| self.def(m.card).r.taps_for.as_ref().map(|f| (m.id, f))).collect()
    }
    /// The colours that the land at i makes besides what it says: by land types that something gave it (305.6), or as The World Tree says.
    pub(super) fn soil(&self, i: usize) -> u8 {
        let m = &self.bf[i];
        if m.moon { return 0 }
        let (mut k, own) = (0, self.def(m.card).subs);
        if self.any.soils {
            for (c, s) in [self.db.plains, self.db.island, self.db.swamp, self.db.mountain, self.db.forest].into_iter().enumerate() { if m.subs & s != 0 && own & s == 0 { k |= 1 << c } }
        }
        let any = |t: &Perm| t.ctrl == m.ctrl && self.def(t.card).r.lend_any_if.as_ref().is_some_and(|(f, c)| self.fits_at(f, i, t.ctrl, t.id) && self.cond(c, &self.ctx(t.ctrl, self.view(self.idx(t.id).unwrap()))));
        if self.rare(LENDS_IF).any(any) { k |= self.deck(m.ctrl).colors }
        k
    }
    /// The types of mana that p's lands could make (32: colourless). `orchards`: also what depends on the opponents' lands. A land that asks the same
    /// question adds nothing.
    pub(super) fn land_types(&self, p: u8, orchards: bool) -> u8 {
        let mut k = 0;
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.ctrl != p || m.types & LAND == 0 { continue }
            if m.moon { k |= 32 }
            for (s, c) in [(self.db.island, 2), (self.db.forest, 16)] { if m.subs & s != 0 { k |= c } }
            k |= self.soil(i);
            if m.blank { continue }
            for a in &self.def(m.card).r.mana {
                if a.cond.as_ref().is_some_and(|c| !self.cond(c, &self.ctx(p, self.view(i)))) { continue }
                k |= match a.c.as_str() {
                    "any" => self.deck(p).colors,
                    "lands" => 0,
                    "opp" => if orchards { self.opp_colors(p) } else { 0 },
                    "own" => self.hues_here(p),
                    "fallen" => self.fallen_colors(p),
                    "among" => self.hues_among(p, a, m.id),
                    "devotion" => (0..5).filter(|&c| self.devotion(p, c) > 0).fold(0, |k, c| k | 1 << c),
                    c => mask_of(c) | if c.contains('H') { m.chosen } else { 0 },
                };
            }
        }
        k
    }
    /// The colours among what `among` names.
    pub(super) fn hues_among(&self, p: u8, a: &ManaAb, id: u32) -> u8 {
        let Some(f) = &a.among else { return 0 };
        (0..self.bf.len()).filter(|&i| self.fits_at(f, i, p, id)).fold(0, |k, i| k | self.view(i).colors) & 31
    }
    /// Mana symbols of colour c among the mana costs of p's permanents; hybrid ones count (700.5).
    pub(super) fn devotion(&self, p: u8, c: usize) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p).map(|m| { let k = &self.def(m.card).cost; k.c[c] as i32 + if k.h.0 >> c & 1 == 1 { k.h.1 as i32 } else { 0 } }).sum()
    }
    /// What the mana ability `a` of the permanent at i makes, if it costs mana: a colour and how much, for each colour.
    fn burst_outs(&self, p: u8, i: usize, a: &ManaAb) -> Vec<(usize, i32)> {
        if a.cond.as_ref().is_some_and(|c| !self.cond(c, &self.ctx(p, self.view(i)))) { return vec![] }
        let n = a.count.as_ref().map_or(a.n, |k| a.n * self.num(k, &self.ctx(p, self.view(i))));
        let mask = match a.c.as_str() { "any" => self.deck(p).colors, "devotion" => 31, c => mask_of(c) };
        (0..5).filter(|&c| mask >> c & 1 == 1).map(|c| (c, if a.c == "devotion" { self.devotion(p, c) } else { n })).collect()
    }
    /// p's mana abilities that cost mana and give more than that.
    fn bursts(&self, p: u8, spell: Option<&View>, skip: u32) -> Vec<Burst> {
        let mut out = vec![];
        for (i, m) in self.bf.iter().enumerate() {
            if m.ctrl != p || m.tapped || m.blank || m.moon || m.stilled || m.detained.is_some() || !self.def(m.card).odd || self.skipped(m, skip) || m.types & CREATURE != 0 && m.sick && m.kw & HASTE == 0 { continue }
            for a in &self.def(m.card).r.mana {
                let Some(cost) = a.burst else { continue };
                if a.only.as_ref().is_some_and(|f| !spell.is_some_and(|v| (v.id == 0 || a.abil) && self.fits(f, v, p, 0))) { continue }
                let outs: Vec<(usize, i32)> = self.burst_outs(p, i, a).into_iter().filter(|x| x.1 > cost.mv()).collect();
                if !outs.is_empty() { out.push(Burst { i, cost, outs, only: a.only.is_some() }) }
            }
        }
        out
    }
    /// How much more mana p has if these abilities are used.
    pub(super) fn burst_gain(&self, p: u8) -> i32 {
        let all = self.bursts(p, None, 0);
        if all.is_empty() { return 0 }
        let have: i32 = self.sources(p, None, 0).iter().map(|s| s.all()).sum::<i32>() - 1;
        all.iter().filter(|b| have >= b.cost.mv()).map(|b| (b.outs.iter().map(|x| x.1).max().unwrap_or(0) - b.cost.mv() - 1).max(0)).sum()
    }
    /// A cost that can't be paid otherwise: first the mana for such an ability, then the rest with what it makes.
    pub(super) fn plan_burst(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32, best: bool) -> Option<Paid> {
        if cost.mv() == 0 { return None }
        for b in self.bursts(p, spell, skip) {
            let mut outs = b.outs;
            outs.sort_by_key(|&(c, n)| (cost.c[c] == 0 && cost.h.0 >> c & 1 == 0, -n));
            for (c, n) in outs {
                let mut g = self.shallow();
                g.bf[b.i].tapped = true;
                let Some(first) = g.plan_rest(p, &b.cost, None, skip, true) else { break };
                for &i in &first.used { g.bf[i].tapped = true }
                g.pl[p as usize].pool = first.pool;
                g.pl[p as usize].pool[c] += n;
                let Some(mut r) = g.plan(p, cost, spell, skip, best) else { continue };
                if b.only { r.pool[c] -= r.pool[c].min(n) }
                r.used.extend(first.used);
                r.used.push(b.i);
                (r.life, r.energy) = (r.life + first.life, r.energy + first.energy);
                r.worn.extend(first.worn);
                return Some(r);
            }
        }
        None
    }
    /// The mana of the permanent at i where that depends on what else is there. None: as its card says.
    pub(crate) fn odd_mana(&self, i: usize) -> Option<i32> {
        let m = &self.bf[i];
        let d = self.def(m.card);
        if !d.odd || m.blank { return None }
        // (three mana once, or for four)
        if m.kw & CANT_UNTAP != 0 && m.types & CREATURE == 0 { return Some(1) }
        let p = m.ctrl;
        Some(d.r.mana.iter().filter(|a| !a.sac && !a.abil_only).map(|a| {
            if let Some(k) = &a.burst { return self.burst_outs(p, i, a).iter().map(|x| x.1 - k.mv()).max().unwrap_or(0) }
            if a.cond.as_ref().is_some_and(|c| !self.cond(c, &self.ctx(p, self.view(i)))) { return 0 }
            let some = match a.c.as_str() { "lands" => self.land_types(p, true), "among" => self.hues_among(p, a, m.id), "H" => m.chosen, _ => 1 };
            if some == 0 { 0 } else { a.count.as_ref().map_or(a.n, |k| a.n * self.num(k, &self.ctx(p, self.view(i)))) }
        }).max().unwrap_or(0))
    }
    /// What `own` counts besides: a Mana Vault that is ready (three mana for once, and it doesn't hurt), and what The One Ring will cost in the rounds after the
    /// next one (`toll` is that): its counters stay.
    pub(crate) fn staples_value(&self, p: u8) -> f32 {
        let life = self.pl[p as usize].life;
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && m.types & CREATURE == 0).map(|m| {
            let d = self.def(m.card);
            let ready = d.odd && !m.tapped && m.kw & CANT_UNTAP != 0;
            let burden = if matches!(d.r.toll, Some(Num::Charge)) { m.charge } else { 0 };
            let v = |n: i32| crate::pilot::life_value(life - n * burden);
            ready as i32 as f32 - if burden > 0 { 0.7 * (v(1) - v(2)) + 0.5 * (v(2) - v(3)) + if 3 * burden >= life && burden < life { DOOMED } else { 0.0 } } else { 0.0 }
        }).sum()
    }
    /// Its mana cost is {0} or {1} (a card without a mana cost has none).
    pub(super) fn costs_little(&self, card: CardId) -> bool {
        let d = self.def(card);
        let none = d.mv == 0 && (matches!(d.r.needs, Some(Cond::NoCost)) || d.r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Suspend { .. }))));
        d.types & LAND == 0 && !d.token && d.cost == Cost { g: d.cost.g.min(1), ..Cost::default() } && !none
    }

    // ---- entering
    /// Mox Diamond: a card is discarded for it, or it doesn't enter.
    pub(super) fn pitch_in(&mut self, p: u8, card: CardId) -> bool {
        let Some(f) = &self.def(card).r.pitch_in else { return true };
        let ok = |g: &Game, c: CardId| g.fits(f, &g.plain_view(c, p), p, 0);
        // one that is a land too many, or that can't be played this turn anyway
        let hint = |g: &Game| {
            let h = &g.pl[p as usize].hand;
            let of: Vec<usize> = (0..h.len()).filter(|&k| ok(g, h[k])).collect();
            let spare = of.len() > 1 || g.active != p || g.pl[p as usize].land_drops <= 0 || g.lands(p) >= 5;
            let gain = |c: CardId| g.color_gain(p, g.def(c).r.mana.iter().fold(0, |k, a| k | g.makes(p, a)));
            of.into_iter().filter(|_| spare).min_by(|&a, &b| gain(h[a]).total_cmp(&gain(h[b])))
        };
        if self.pl[p as usize].hand.iter().any(|&c| ok(self, c)) {
            let k = self.choose_hand(p, "Discard which land, so that it enters?", Some(card), true, ok, hint);
            if let Some(k) = k.filter(|_| !self.over) { self.discard_at(p, k); return true }
        }
        say!(self, "    {} doesn't enter", self.def(card).name);
        false
    }
    /// The game begins: Gemstone Caverns for everybody but the starting player.
    pub(crate) fn lucky(&mut self) {
        for p in self.opps(self.active) {
            while let Some(k) = self.pl[p as usize].hand.iter().position(|&c| self.def(c).r.luck) {
                let card = self.pl[p as usize].hand[k];
                let title = self.titled(p, || format!("Begin the game with {} on the battlefield, and exile a card from your hand?", self.def(card).name));
                if !self.choose_may(p, &title, Some(card), |_| true) || self.over { break }
                self.pl[p as usize].hand.remove(k);
                say!(self, "{} begins with {} on the battlefield", self.name(p), self.def(card).name);
                let id = self.enter(card, p, p, 0, false, false, None);
                if let Some(i) = self.idx(id) { self.bf[i].charge = 1 }
                let k = self.choose_hand(p, "Exile which card from your hand?", Some(card), false, |_, _| true, |g| g.worst_card(p));
                if self.over { return }
                if let Some(k) = k {
                    let c = self.pl[p as usize].hand.remove(k);
                    say!(self, "    exiles {}", self.def(c).name);
                    self.pl[p as usize].gone.push(c);
                }
            }
        }
        self.settle();
    }
    /// A Saga's last chapter has triggered: its other abilities can be used in answer.
    pub(super) fn last_chapter(&mut self, id: u32, n: usize) {
        let Some(i) = self.idx(id) else { return };
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        if !(0..self.def(card).r.act.len()).any(|k| self.legal(p, Action::Ability(id, k as u8, 0))) { return }
        let kill = |g: &mut Game| {
            let Some(i) = g.idx(id) else { return };
            let mut c = g.ctx(p, g.view(i));
            if let Some(fx) = g.def(card).r.chapters.get(n - 1) { g.run(fx, &mut c) }
            if let Some(i) = g.idx(id) { g.leave(i, How::Destroy) }
        };
        if let Some(h) = &mut self.human { h.by = Some((card, p)) }
        self.doom = Some(How::Sacrifice);
        self.respond_sac(p, &[id], &kill);
        self.doom = None;
        self.settle();
    }

    // ---- counterspells
    /// The counterspell at h costs q nothing at all (and isn't countered for that).
    pub(super) fn free_way(&self, q: u8, h: usize) -> bool {
        let Some(k) = &self.def(self.pl[q as usize].hand[h]).r.other else { return false };
        k.cost.mv() == 0 && k.exile.is_none() && k.sac.is_none() && k.life == 0 && k.gift_life == 0 && !self.no_free(q) && self.legal(q, Action::Cast(From::Hand(h), 1))
    }
    fn is_pact(&self, card: CardId) -> bool { self.def(card).r.spell.iter().any(|f| matches!(f, Fx::Owe { .. })) }
    /// Can q pay at its next upkeep what it owes and this as well, with lands and what else stays?
    fn pays_later(&self, q: u8, card: CardId) -> bool {
        let mut g = self.probe();
        g.bf.retain(|m| m.ctrl != q || m.types & CREATURE == 0 && !g.db.hot.get(m.card as usize).is_some_and(|d| d.kw & CANT_UNTAP != 0));
        for m in g.bf.iter_mut().filter(|m| m.ctrl == q) { m.tapped = m.stun > 0 || m.exerted }
        g.pl[q as usize].pool = [0; 6];
        g.active = q;
        let mut all = Cost::default();
        let more = self.def(card).r.spell.iter().filter_map(|f| if let Fx::Owe { cost } = f { Some(*cost) } else { None });
        for k in self.pl[q as usize].owes.iter().copied().chain(more) { for c in 0..5 { all.c[c] += k.c[c] } all.g += k.g }
        // (Treasures may be gone by then)
        !g.sources(q, None, 0).is_empty() && { g.bf.retain(|m| m.ctrl != q || !g.db.cards.get(m.card as usize).is_some_and(|d| d.once)); g.can_pay(q, &all, None, 0) }
    }
    /// May q's pilot use this card in answer to the spell on top of the stack? A Pact only if it can be paid, or if all is lost otherwise.
    pub(super) fn answer_ok(&self, q: u8, k: usize) -> bool {
        let card = self.pl[q as usize].hand[k];
        if !self.is_pact(card) || self.pays_later(q, card) { return true }
        if self.in_combo || self.in_loop { return true }
        let Some(s) = self.stack.last().copied() else { return false };
        let mut g = self.probe();
        g.stack.pop();
        g.resolve_spell_inner(s.ctrl, s.card, s.x, false);
        g.settle();
        !g.pl[q as usize].alive
    }
    /// Which of several counterspells first: in q's own turn, where mana has other uses, the free ones; in the others' turns those for mana. Then what costs a card
    /// more, and a Pact.
    pub(super) fn answer_tier(&self, q: u8, k: usize) -> i32 {
        let card = self.pl[q as usize].hand[k];
        if self.is_pact(card) { return 3 }
        let way = self.counter_way(q, k);
        if way == 1 && self.def(card).r.other.as_ref().is_some_and(|o| o.exile.is_some() || o.sac.is_some()) { return 2 }
        (way == 1) as i32 ^ (self.active == q) as i32
    }
    /// How much more a spell has to matter since the answer costs another card.
    pub(crate) fn dear_answer(&self, q: u8, p: u8, card: CardId, x: i32) -> f32 {
        if self.depth > 0 { return 0.0 }
        let v = self.spell_view(card, p, x, false);
        self.counterspell(q, p, &v).map_or(0.0, |k| match self.answer_tier(q, k) { 2 => PITCHED, 3 => OWED, _ => 0.0 })
    }

    // ---- what saves everything
    fn fades(&self, a: Action, q: u8) -> bool { a.cast().and_then(|(f, _)| self.from_card(q, f)).is_some_and(|c| self.def(c).r.spell.iter().any(|f| matches!(f, Fx::Fade | Fx::Perch))) }
    /// q's spells and abilities of that kind that can be used now, the ways to pay for each.
    pub(super) fn rescuers(&self, q: u8) -> Vec<Action> {
        if self.split_second() { return vec![] }
        let h = &self.pl[q as usize].hand;
        let mut out = vec![];
        for (k, &c) in h.iter().enumerate() {
            let r = &self.def(c).r;
            if !r.guard || self.def(c).types & PERMANENT != 0 || h[..k].contains(&c) { continue }
            let xs = if self.free_way(q, k) { 1..2 } else if r.other.is_some() || r.kicker.is_some() { 0..2 } else { 0..1 };
            out.extend(xs.map(|x| Action::Cast(From::Hand(k), x)).filter(|&a| self.legal(q, a)));
        }
        for m in self.bf.iter().filter(|m| m.ctrl == q && !m.blank && self.def(m.card).r.guard) {
            out.extend(self.def(m.card).r.act.iter().enumerate().filter(|(_, a)| a.sac || a.exile_self).map(|(k, _)| Action::Ability(m.id, k as u8, 0)).filter(|&a| self.legal(q, a)));
        }
        out
    }
    /// The best of these when many of q's permanents are about to go (`kill`), if it is worth it.
    fn best_guard(&self, q: u8, kill: &dyn Fn(&mut Game)) -> Option<Action> {
        let w = self.weights(q);
        let after = |a: Option<Action>| {
            let mut g = self.probe();
            if let Some(a) = a { g.act(q, a) }
            kill(&mut g);
            g.settle();
            g.score(q, &w)
        };
        let acts = self.perches(q);
        if acts.is_empty() { return None }
        let base = after(None);
        let dear = |a: Action| if self.any.staples && self.fades(a, q) && a.cast().is_some_and(|x| x.1 == 0) { DEAR } else { 0.0 };
        let best = acts.into_iter().map(|a| (after(Some(a)) - dear(a), a)).fold(None, |b: Option<(f32, Action)>, x| if b.is_none_or(|b| x.0 > b.0) { Some(x) } else { b })?;
        (best.0 > base + 0.5).then_some(best.1)
    }
    /// The pilot's answer to a sweeper.
    pub(super) fn guard_all(&mut self, q: u8, kill: &dyn Fn(&mut Game)) {
        let Some(a) = self.best_guard(q, kill) else { return };
        say!(self, "  {} responds:", self.name(q));
        self.act(q, a);
    }
    /// The same for one permanent that something harmful is aimed at.
    fn rescuer_for(&self, q: u8, id: u32) -> Option<Action> {
        let i = self.idx(id)?;
        // (only against what takes it away: a counter or two less, or a tapped creature, isn't worth a card)
        if self.doom.is_none() && (self.hurt == 0 || self.hurt < self.bf[i].t - self.bf[i].dmg) { return None }
        let acts = self.rescuers(q);
        if acts.is_empty() { return None }
        let w = self.weights(q);
        let (base, worth) = (self.score(q, &w), self.perm_value(i) + if self.is_commander(&self.bf[i]) { 1.0 } else { 0.0 });
        let dies = self.doom == Some(How::Destroy) || self.doom.is_none() && self.hurt > 0;
        let gain = |a: Action| {
            let mut g = self.probe();
            if let Action::Ability(..) = a { g.force = Some(id) }
            g.act(q, a);
            let safe = match g.idx(id) {
                None => g.phased.iter().any(|x| x.perms.iter().any(|m| m.id == id)),
                Some(j) => dies && g.bf[j].kw & INDESTRUCTIBLE != 0 || !self.sweep && g.bf[j].kw & HEXPROOF != 0,
            };
            safe.then(|| worth - (base - g.score(q, &w)) - if self.fades(a, q) { 2.0 * DEAR } else { 0.0 })
        };
        acts.into_iter().filter_map(|a| gain(a).map(|v| (v, a))).fold(None, |b: Option<(f32, Action)>, x| if b.is_none_or(|b| x.0 > b.0) { Some(x) } else { b }).filter(|b| b.0 > 1.0).map(|b| b.1)
    }
    pub(super) fn guard_one(&mut self, q: u8, id: u32) -> bool {
        let Some(a) = self.rescuer_for(q, id) else { return false };
        say!(self, "  {} responds:", self.name(q));
        self.guard_act(q, a, id);
        true
    }
    pub(super) fn guard_act(&mut self, q: u8, a: Action, id: u32) {
        if let Action::Ability(..) = a { self.force = Some(id) }
        self.act(q, a);
        self.force = None;
    }
    /// A person's hint.
    pub(super) fn guard_pick(&self, q: u8, ids: &[u32], kill: Option<&dyn Fn(&mut Game)>) -> Option<Action> {
        match kill { Some(k) => self.best_guard(q, k), None => ids.iter().find_map(|&x| self.rescuer_for(q, x)) }
    }

    // ---- the pilot: when
    /// Is this the time for such a card? What protects waits for an answer or a fight, what forbids spells for `hush_first`.
    pub(super) fn staple_time(&self, p: u8, c: CardId) -> bool {
        let r = &self.def(c).r;
        if r.guard && self.def(c).types & PERMANENT == 0 {
            if self.phase != Phase::Combat || self.end_step { return false }
            let hits: i32 = self.bf.iter().filter(|m| m.attacking == Some(p)).map(hits_for).sum();
            // (what saves the player's life, only then)
            if r.spell.iter().any(|f| matches!(f, Fx::Fade | Fx::Steady)) { return self.active != p && hits >= self.pl[p as usize].life }
            return self.active == p || hits > 0;
        }
        if r.spell.iter().any(|f| matches!(f, Fx::Forbid { .. })) { return false }
        // a card for the next draw
        if let Some(Fx::OnTop) = r.spell.first() { return self.end_step && self.opps(self.active).first() == Some(&p) && self.best_back(p).is_some() }
        true
    }
    /// The card in p's own graveyard that it wants back most.
    fn best_back(&self, p: u8) -> Option<usize> {
        let gy = &self.pl[p as usize].gy;
        (0..gy.len()).filter(|&k| self.def(gy[k]).types & LAND == 0 && !self.stashed(p, gy[k])).max_by(|&a, &b| self.want(p, gy[a]).total_cmp(&self.want(p, gy[b])))
    }
    /// Can somebody still answer in p's turn?
    fn answers_left(&self, p: u8, blue: bool) -> bool {
        self.opps(p).into_iter().any(|q| !self.pl[q as usize].hand.is_empty() && self.mana_available(q) >= 1 + blue as i32 && (!blue || self.deck(q).colors & 2 != 0))
    }
    /// What comes before a play that wins: nobody casts anything any more (Silence, Ranger-Captain of Eos). And before a big spell: it can't be countered
    /// (Mistrise Village).
    pub(crate) fn hush_first(&self, p: u8) -> Option<Action> {
        if self.depth > 0 || self.playout || self.active != p || self.phase == Phase::Combat { return None }
        let forbids = |fx: &[Fx]| fx.iter().any(|f| matches!(f, Fx::Forbid { .. }));
        let h = &self.pl[p as usize].hand;
        let mut acts: Vec<Action> = (0..h.len()).filter(|&k| forbids(&self.def(h[k]).r.spell)).map(|k| Action::Cast(From::Hand(k), 0)).collect();
        let mut sure = None;
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.hot(m.card).rare & HUSHES != 0) {
            for (k, a) in self.def(m.card).r.act.iter().enumerate() {
                if forbids(&a.fx) { acts.push(Action::Ability(m.id, k as u8, 0)) }
                if matches!(a.fx.first(), Some(Fx::NextSure)) && !self.pl[p as usize].sure_next { sure = sure.or(Some(Action::Ability(m.id, k as u8, 0)).filter(|&a| self.legal(p, a))) }
            }
        }
        acts.retain(|&a| self.legal(p, a));
        if self.forbidden.iter().any(|x| x.0 == p) { acts.clear() }
        if !acts.is_empty() && self.answers_left(p, false) {
            let wins = |mut g: Game| {
                g.depth = 1;
                if !g.deck(p).combos.is_empty() && g.steps_ahead(p).is_some_and(|x| x.1) { return true }
                if g.phase != Phase::Main1 { return false }
                g.attack_now();
                g.over && g.pl[p as usize].alive
            };
            if wins(self.probe()) {
                for a in acts {
                    let mut g = self.probe();
                    g.act(p, a);
                    if wins(g) { return Some(a) }
                }
            }
        }
        let sure = sure.filter(|_| self.answers_left(p, true))?;
        let big = |a: Action| a.cast().and_then(|(f, _)| self.from_card(p, f)).filter(|&c| self.def(c).mv >= BIG_SPELL || self.deck(p).leads(c) && self.def(c).mv >= BIG_SPELL - 1);
        let r = self.ranked(p, self.actions(p, false));
        let (c, a) = r.first().filter(|x| x.0 > 2.0).and_then(|x| Some((big(x.1)?, x.1)))?;
        let mut g = self.probe();
        g.act(p, sure);
        (g.legal(p, a) && a.cast().is_some_and(|(f, _)| g.from_card(p, f) == Some(c))).then_some(sure)
    }
    /// The upkeep of a player who has a combo ready but for one card: nobody casts anything this turn.
    pub(super) fn hush_upkeep(&mut self, p: u8) {
        if self.depth > 0 || self.over || !self.pl[p as usize].alive || self.pl[p as usize].hand.len() < 3 || self.deck(p).combos.is_empty() { return }
        for q in self.opps(p) {
            if self.is_human(q) { continue }
            let h = &self.pl[q as usize].hand;
            let Some(a) = (0..h.len()).filter(|&k| self.def(h[k]).types & INSTANT != 0 && self.def(h[k]).r.spell.iter().any(|f| matches!(f, Fx::Forbid { .. }))).map(|k| Action::Cast(From::Hand(k), 0)).find(|&a| self.legal(q, a)) else { continue };
            let near = self.deck(p).combos.iter().any(|&k| {
                let c = &self.db.combos[k];
                let miss = c.need.iter().filter(|n| self.bf.iter().filter(|m| m.ctrl == p && !m.blank && n.cards.contains(&m.card)).count() < n.count.max(1)).count();
                miss == 1 && c.need.len() > 1 && c.cost.mv() <= self.mana_available(p)
            });
            if !near { continue }
            say!(self, " {} in the upkeep:", self.name(q));
            self.act(q, a);
            return;
        }
    }
    /// Cards from the top that can be played this turn come before the land for the turn.
    pub(crate) fn dig_before_land(&self, p: u8) -> Option<Action> {
        let digs = |c: CardId| self.def(c).r.pick_one.iter().flatten().any(|f| matches!(f, Fx::Impulse { until: Until::Eot, .. }));
        if !self.pl[p as usize].hand.iter().any(|&c| digs(c)) { return None }
        let acts = self.actions(p, false).into_iter().filter(|a| a.cast().and_then(|(f, _)| self.from_card(p, f)).is_some_and(digs)).collect();
        self.ranked(p, acts).first().filter(|r| r.0 > 0.05).map(|r| r.1)
    }

    // ---- effects
    pub(super) fn apply_staples(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::Tax { cost, more, fx: then } => {
                let q = c.it.ctrl;
                // (seven cards drawn at once are one question)
                let (db, piles) = (self.db, self.piles.clone());
                let had = self.queue.len();
                self.queue.retain(|r| !(r.src.id == c.src.id && r.ctrl == me && r.it.ctrl == q && r.trig(db, &piles).fx.first().is_some_and(|f| std::ptr::eq(f, fx))));
                let n = (1 + had - self.queue.len()) as i32;
                let mut one = *cost;
                one.g += self.num(more, c).clamp(0, 100) as u8;
                let times = |k: i32| { let mut x = one; x.g = (x.g as i32 * k).min(250) as u8; for i in 0..5 { x.c[i] *= k as u8 } x };
                let most = if self.pl[q as usize].alive { (1..=n).take_while(|&k| self.can_pay(q, &times(k), None, 0)).last().unwrap_or(0) } else { 0 };
                // it is paid with mana that has nothing better to do; a Treasure for somebody else isn't as bad as a card
                let price = if then.iter().any(|f| matches!(f, Fx::Token { .. })) { 1.5 } else { 2.5 };
                let hint = |s: &Game| (1..=most).take_while(|&k| { let mut g = s.probe(); g.pay(q, &times(k), None, 0); s.prospects(q) - g.prospects(q) + s.toll_worth(q, &times(k), None) < price * k as f32 }).last().unwrap_or(0);
                let k = if most == 0 { 0 } else if n == 1 {
                    let title = self.titled(q, || format!("Pay {}? If not, for {}: {}", cost_text(&one), self.name(me), self.words(then)));
                    self.choose_may(q, &title, about, |g| hint(g) > 0) as i32
                } else {
                    let of: Vec<i32> = (0..=most).collect();
                    let title = self.titled(q, || format!("{} times: pay {}? If not, for {}: {}. How often do you pay?", n, cost_text(&one), self.name(me), self.words(then)));
                    self.choose_number(q, &title, about, &of, |g| hint(g) as usize) as i32
                };
                if self.over { return }
                if k > 0 {
                    say!(self, "    {} pays {}", self.name(q), times(k).mv());
                    self.pay(q, &times(k), None, 0);
                }
                for _ in k..n { self.run(then, c) }
            }
            Fx::Haven => {
                say!(self, "    {} has protection from everything", self.name(me));
                self.pl[me as usize].haven = true;
            }
            Fx::Fade => {
                let x = std::mem::replace(&mut c.x, 1);
                self.apply(&PERCH, c);
                c.x = x;
            }
            Fx::Steady => {
                say!(self, "    the life total of {} can't change this turn", self.name(me));
                self.pl[me as usize].fixed = Some(self.pl[me as usize].life);
            }
            Fx::HexYou => self.pl[me as usize].hexed = true,
            Fx::Forbid { f } => {
                say!(self, "    the opponents of {} can't cast {}spells this turn", self.name(me), if f.0.is_empty() { "" } else { "noncreature " });
                self.forbidden.push((me, f));
            }
            Fx::NextSure => self.pl[me as usize].sure_next = true,
            Fx::Etch { f } => {
                let mut of: Vec<CardId> = self.pl[me as usize].hand.clone();
                of.retain(|&k| self.fits(f, &self.card_view(k, me), me, 0));
                of.sort();
                of.dedup();
                if !self.is_human(me) {
                    // (what makes a colour of the deck; the least wanted first)
                    of.retain(|&k| self.def(k).colors & self.deck(me).colors != 0);
                    of.sort_by(|&a, &b| self.want(me, a).total_cmp(&self.want(me, b)));
                    of.truncate(6);
                }
                if of.is_empty() { return }
                let id = c.src.id;
                let go = |g: &mut Game, k: usize| if let (Some(&card), Some(i)) = (of.get(k), g.idx(id)) {
                    let h = &mut g.pl[me as usize].hand;
                    let at = h.iter().position(|&x| x == card).unwrap();
                    h.remove(at);
                    g.bf[i].chosen = g.def(card).colors;
                    g.pl[me as usize].gone.push(card);
                };
                let k = if self.depth > 1 { 0 } else { self.ask_each(me, "Exile which card from your hand?", about, of.len() + 1, |_, k| or_none(of.get(k).map(|&x| Pick::Hand(x))), go) };
                if let Some(&x) = of.get(k) { say!(self, "    exiles {}", self.def(x).name) }
                go(self, k);
            }
            Fx::Siphon => if let Some(n) = self.stack.last().map(|s| s.mv).filter(|&n| n > 0) {
                self.pl[me as usize].sculpt += n;
                say!(self, "    {} will have {n} {{C}}", self.name(me));
            },
            Fx::OnTop => {
                let hint = |g: &Game| g.best_back(me).map(|k| (me, k)).or_else(|| (0..g.pl.len() as u8).filter(|&q| g.pl[q as usize].alive && !g.pl[q as usize].gy.is_empty()).map(|q| (q, 0)).next());
                let Some((q, k)) = self.choose_grave(me, "Which card goes on top of its owner's library?", about, false, |_, _, _| true, hint) else { return };
                if self.over { return }
                let card = self.pl[q as usize].gy.remove(k);
                say!(self, "    {} goes on top of the library of {}", self.def(card).name, self.name(q));
                let o = &mut self.pl[q as usize];
                o.library.push(card);
                (o.known_top, o.topped) = (true, q == me);
                if q == me { o.plan = Some(card) }
            }
            Fx::Peek => if self.is_human(me) {
                let of = self.open_players(me, false);
                let q = self.choose_player(me, "Look at whose hand?", about, &of, |g| of.iter().copied().max_by_key(|&q| g.pl[q as usize].hand.len()));
                let Some(q) = q.filter(|_| !self.over) else { return };
                say!(self, "    {} has in hand: {}", self.name(q), self.pl[q as usize].hand.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", "));
            },
            Fx::ToWeak { fx } => {
                let of = self.open_players(me, false);
                let src = c.src;
                let weak = |g: &Game| { let w = g.weights(me); of.iter().copied().min_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize])) };
                let Some(q) = self.choose_player(me, "Which opponent?", about, &of, weak) else { return };
                self.run(fx, &mut Ctx { that: q, ..self.ctx(me, src) });
            }
            _ => unreachable!(),
        }
    }
}
#[cfg(test)]
impl Game {
    pub fn counterspell_for(&self, q: u8, p: u8, v: &View) -> bool { self.counterspell(q, p, v).is_some() }
    pub fn pay_now(&mut self, p: u8, cost: &Cost) { self.pay(p, cost, None, 0); self.settle() }
    pub fn untap(&mut self, id: u32) { if let Some(i) = self.idx(id) { self.bf[i].tapped = false } }
    pub fn small_cost(&self, c: CardId) -> bool { self.costs_little(c) }
}
