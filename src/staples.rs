//! What the most played cards need: bans on casting, taxes that somebody may pay, mana that costs mana or depends on what else is there, added
//! land types, free spells with a condition, protection for everything at once. What has to be looked for goes by `any.staples`.
//! Further down what replaces and watches events, and at the end what is played from the library and the graveyard (`any.zones`).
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
// ------------------------------------------------------------------ what replaces an event, what watches it, triggers that happen once more
/// A player who can't lose and is this far below zero: nothing watches any more how that goes on (Exquisite Blood with Enduring Tenacity).
const BOTTOMLESS: i32 = -400;
/// So many losses of life within one play are a circle.
const RUNS: i32 = 100;
/// No more tokens at once than this many times as many.
const TIMES: i32 = 16;
/// What each Treasure is worth on top while something waits for five of them.
const HOARD: f32 = 0.3;
/// The least that a creature with flash has to gain in answer to a search or a draw.
const SPRUNG: f32 = 0.5;

impl Game {
    // ---- life
    /// q loses n life: by damage, as a price or by an effect.
    pub(crate) fn lose_life(&mut self, q: u8, n: i32) {
        if !self.any.bleeds || n <= 0 { self.pl[q as usize].life -= n; return }
        let p = self.active;
        let n = if p == q { n } else { self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.lose_times).filter(|&k| k > 1).fold(n, |a, k| a.saturating_mul(k).min(HUGE)) };
        // (a drain that feeds itself and won't end before the player is out: the rest of it at once)
        self.bleeding += 1;
        let n = if self.bleeding > RUNS && self.drained_by_itself(q) { n.max(self.pl[q as usize].life) } else { n };
        let o = &mut self.pl[q as usize];
        let was = o.life;
        o.life -= n;
        // (a life total that can't change: nothing is lost)
        if o.fixed.is_some() || o.aegis.is_some() || was < BOTTOMLESS { return }
        let v = self.card_view(self.deck(q).commander, q);
        self.emit_n(Ev::LostLife, v, q, n);
    }
    /// Somebody gains what q loses and makes q lose what they gain, and nothing keeps q from losing.
    fn drained_by_itself(&self, q: u8) -> bool {
        let has = |p: u8, on: Ev, ok: &dyn Fn(&Fx) -> bool| self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == on && t.fx.first().is_some_and(ok)));
        !self.unlosing(q) && !self.rare(CANT_LOSE).any(|m| m.ctrl == q)
            && self.opps(q).into_iter().any(|p| has(p, Ev::LostLife, &|f| matches!(f, Fx::Life { n: Num::Amount, .. })) && has(p, Ev::GainLife, &|f| matches!(f, Fx::LoseLife { n: Num::Amount, .. })))
    }
    /// Whom a loss of n life with one target is for: somebody it kills, else the biggest threat; nobody who can't lose while there are others.
    pub(super) fn bleeds_best(&self, p: u8, n: i32) -> Option<u8> {
        let mut of = self.open_players(p, false);
        let safe = |q: u8| self.unlosing(q) || self.rare(CANT_LOSE).any(|m| m.ctrl == q);
        if of.iter().any(|&q| !safe(q)) { of.retain(|&q| !safe(q)) }
        let dead: Vec<u8> = of.iter().copied().filter(|&q| self.pl[q as usize].life <= n).collect();
        // (once it runs by itself, one after the other)
        let runs = self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::LostLife && matches!(t.fx.first(), Some(Fx::Life { .. }))));
        if dead.is_empty() && runs { return of.into_iter().min_by_key(|&q| self.pl[q as usize].life) }
        (if dead.is_empty() { of } else { dead }).into_iter().map(|q| (self.threat(p, q), q)).reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|x| x.1)
    }

    // ---- triggers that happen once more
    /// How often a triggered ability of `src` triggers besides, because of what p controls (Roaming Throne, Teysa Karlov). Only abilities of permanents.
    #[inline]
    pub(super) fn again_by(&self, ev: Ev, it: &View, src: &View, p: u8) -> usize {
        if self.any.rare & TWICE == 0 || src.id == 0 { return 0 }
        self.twice_by(ev, it, src, p)
    }
    fn twice_by(&self, ev: Ev, it: &View, src: &View, p: u8) -> usize {
        let cause = |on: &str| match on {
            "attack" | "attack_own" => matches!(ev, Ev::Attack | Ev::AttackSelf | Ev::AttackGroup | Ev::AttackPlayer | Ev::AttackWith) && (on == "attack" || it.ctrl == p),
            "die" => matches!(ev, Ev::Die | Ev::DieSelf | Ev::DieWaned) || matches!(ev, Ev::Leave | Ev::Grave | Ev::GraveSelf) && it.types & CREATURE != 0 && it.id == self.last_dead || ev == Ev::Buried && self.falling == Some(true),
            "land" => matches!(ev, Ev::Enter | Ev::EnterSelf) && it.types & LAND != 0,
            _ => true,
        };
        self.rare(TWICE).filter(|m| m.ctrl == p).map(|m| self.def(m.card).r.twice.iter().filter(|t| cause(&t.on) && self.fits(&t.f, src, p, m.id)).count()).sum()
    }
    /// A source has dealt exactly 1 damage: to the permanent at i, or to player q.
    pub(super) fn pinged(&mut self, src: &View, i: Option<usize>, q: u8) {
        let bit = 1u128 << Ev::Pinged as u32;
        for j in 0..self.bf.len() {
            let m = &self.bf[j];
            if m.ctrl != src.ctrl || m.id == src.id || m.blank || self.hot(m.card).trig_mask & bit == 0 { continue }
            let (card, v) = (m.card, self.view(j));
            let (it, n) = i.map_or((*src, 0), |i| (self.view(i), self.bf[i].id as i32));
            for (k, t) in self.def(card).r.trig.iter().enumerate() {
                if t.on != Ev::Pinged || !self.fits(&t.f, src, v.ctrl, v.id) { continue }
                for _ in 0..1 + self.again_by(Ev::Pinged, src, &v, v.ctrl) { self.queue.push(Pending { src: v, ctrl: v.ctrl, idx: k as u8, it, that: q, n, x: 0 }) }
            }
        }
    }
    /// Cards that have left a graveyard since the last look.
    pub(super) fn watch_piles(&mut self) {
        for q in 0..self.pl.len() {
            if self.pl[q].gy == self.pl[q].pile_seen { continue }
            let now = self.pl[q].gy.clone();
            let mut left = now.clone();
            let mut gone = vec![];
            for &c in &self.pl[q].pile_seen { if let Some(k) = left.iter().position(|&x| x == c) { left.swap_remove(k); } else { gone.push(c) } }
            self.pl[q].pile_seen = now;
            let n = gone.len() as i32;
            for &c in &gone { let v = self.plain_view(c, q as u8); self.emit(Ev::CardLeft, v, q as u8) }
            if let Some(&c) = gone.first() { let v = self.plain_view(c, q as u8); self.emit_n(Ev::CardsLeft, v, q as u8, n) }
        }
    }
    /// "It" shares its name with no other creature of c's player and no creature card in their graveyard. A face-down one has no name.
    pub(super) fn new_name(&self, c: &Ctx) -> bool {
        if self.idx(c.it.id).is_some_and(|i| self.bf[i].turned && self.def(self.bf[i].card).token && self.bf[i].types & CREATURE != 0) { return true }
        let name = &self.def(c.it.card).name;
        !self.bf.iter().any(|m| m.ctrl == c.ctrl && m.id != c.it.id && m.types & CREATURE != 0 && self.def(self.looks(m)).name == *name) && !self.pl[c.ctrl as usize].gy.iter().any(|&k| self.def(k).types & CREATURE != 0 && self.def(k).name == *name)
    }

    // ---- cards drawn
    /// p would draw n cards: how many it is, with what doubles each of them but the first one of p's own draw step.
    pub(super) fn drawn_out(&self, p: u8, n: i32) -> i32 {
        if n <= 0 { return n }
        let k = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.draw_times).filter(|&k| k > 1).fold(1, |a, k| (a * k).min(64));
        if k == 1 { return n }
        let first = (self.step_draw == Some(p)) as i32;
        first + (n - first) * k
    }
    /// Somebody keeps p from drawing another card this turn (Narset).
    pub(super) fn no_more(&self, p: u8) -> bool { self.pl[p as usize].drawn >= 1 && self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.draw_cap) }
    /// p would draw from an empty library, and wins instead (Laboratory Maniac).
    pub(super) fn wins_by_drawing(&mut self, p: u8) {
        if self.any.gifts && self.has(p, |r| r.mercy) || self.opps(p).into_iter().any(|q| self.rare(CANT_LOSE).any(|m| m.ctrl == q)) { say!(self, "    {} can't win the game", self.name(p)); return }
        say!(self, "    {} draws from an empty library and wins the game", self.name(p));
        for q in self.opps(p) { self.pl[q as usize].beaten = true }
    }

    // ---- counters
    pub(super) fn grows_now(&self, g: &Growth, m: &Perm) -> bool { g.cond.as_ref().is_none_or(|k| self.cond(k, &self.ctx(m.ctrl, self.view(self.idx(m.id).unwrap())))) }
    /// Counters of other kinds than +1/+1 are put on the permanent at i: so many times as many. `rule`: as a cost, or because the rules say so.
    pub(super) fn swelled(&self, i: usize, rule: bool) -> i32 {
        if !self.any.events { return 1 }
        let p = self.bf[i].ctrl;
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).flat_map(|m| self.def(m.card).r.growth.iter().map(move |g| (m, g)))
            .filter(|(m, g)| g.all && (g.costs || !rule) && self.grows_now(g, m) && self.fits_at(&g.f, i, p, m.id)).fold(1, |a, (_, g)| (a * g.times).min(TIMES))
    }
    /// The same for what p puts on players and on what others control.
    pub(super) fn swells(&self, p: u8) -> i32 {
        if !self.any.events { return 1 }
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).flat_map(|m| self.def(m.card).r.growth.iter().map(move |g| (m, g))).filter(|(m, g)| g.costs && self.grows_now(g, m)).fold(1, |a, (_, g)| (a * g.times).min(TIMES))
    }
    /// The chapters of a Saga from this one on, up to its lore counters.
    pub(super) fn chapters(&mut self, id: u32, from: i32) {
        let Some(to) = self.idx(id).map(|i| self.bf[i].charge) else { return };
        for k in from..=to {
            if self.over || self.idx(id).is_none() { return }
            if k < to { self.reading = Some(k) }
            self.chapter(id);
            self.reading = None;
        }
    }

    // ---- tokens
    /// A token is created for p, `k` times as many by what doubles all tokens: how many times it is with what counts for this one only, and what comes along
    /// enters (once for all that is created together). First what adds, then what doubles.
    pub(super) fn mint(&mut self, card: CardId, p: u8, tapped: bool, k: i32) -> i32 {
        let of = |g: &Game, card: CardId| { let v = g.plain_view(card, p); let v = View { token: true, ..v }; g.bf.iter().filter(|m| m.ctrl == p && !m.blank).flat_map(|m| g.def(m.card).r.mints.iter().map(move |x| (m.id, x))).filter(|(id, x)| g.fits(&x.f, &v, p, *id)).collect::<Vec<_>>() };
        let times = |g: &Game, card: CardId| of(g, card).into_iter().filter(|x| x.1.times > 1).fold(k, |a, x| (a * x.1.times).min(TIMES));
        let kind = |x: &Mint| x.name.as_ref().map(|n| self.db.index[n]);
        let more: Vec<(u32, CardId)> = of(self, card).into_iter().filter(|x| !self.minted.contains(&x.0)).filter_map(|(id, x)| Some((id, kind(x)?))).collect();
        let (copy, pt) = (self.token_copy.take(), self.token_pt.take());
        for (id, t) in more {
            self.minted.push(id);
            for _ in 0..times(self, t) {
                if self.bf.iter().filter(|m| m.ctrl == p).count() >= 150 { break }
                say!(self, "    {} gets a {} as well", self.name(p), self.def(t).name);
                let new = self.enter_as(t, p, p, 0, tapped, false, None, false);
                if let (Some(until), Some(i)) = (copy, self.idx(new)) { self.bf[i].until = until }
            }
        }
        (self.token_copy, self.token_pt) = (copy, pt);
        times(self, card)
    }

    // ---- entering
    /// What is chosen, or happens by itself, as this enters.
    pub(super) fn enters(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        if self.def(card).r.less_type > 0 {
            const OF: [(&str, u8); 5] = [("Artifact", ARTIFACT), ("Creature", CREATURE), ("Enchantment", ENCHANTMENT), ("Instant", INSTANT), ("Sorcery", SORCERY)];
            let most = |g: &Game| {
                // (what is still to be cast, and generic mana to save)
                let n = |t: u8| { let q = &g.pl[p as usize]; let v = |c: &CardId| (g.def(*c).types & t != 0 && g.def(*c).cost.g + g.def(*c).cost.x > 0) as i32; q.library.iter().map(v).sum::<i32>() + 4 * q.hand.iter().map(v).sum::<i32>() };
                (0..5).max_by_key(|&k| (n(OF[k].1), std::cmp::Reverse(k))).unwrap()
            };
            let k = self.ask_by(p, "Choose a card type", Some(card), 5, |_, k| Pick::Text(OF[k].0.into()), most);
            say!(self, "    chooses {}", OF[k].0.to_lowercase());
            if let Some(i) = self.idx(id) { self.bf[i].chosen = OF[k].1 }
        }
        // (riot: "they enter with your choice", once for each such permanent)
        let v = self.view(self.idx(id).unwrap());
        let n = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && m.id != id && self.def(m.card).r.riot.as_ref().is_some_and(|f| self.fits(f, &v, p, m.id))).count();
        for _ in 0..n {
            let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(id) { if k == 0 { g.bf[i].counters += g.grown(i, 1) } else { g.bf[i].ckw |= HASTE } g.refresh() };
            let strike = self.active == p && self.phase == Phase::Main1 && self.attack_ahead() && v.kw & HASTE == 0;
            let hint = |g: &Game| {
                if !strike || g.depth > 1 || g.playout || g.tired() { return (strike && v.p >= 3) as usize }
                let w = g.weights(p);
                let after = |k: usize| { let mut h = g.probe(); go(&mut h, k); h.attack_now(); h.score(p, &w) };
                (after(1) > after(0)) as usize
            };
            let k = self.ask_by(p, "Riot: which one?", Some(card), 2, |_, k| Pick::Text(["A +1/+1 counter", "Haste"][k].into()), hint);
            say!(self, "    {} has riot: {}", self.def(card).name, ["a +1/+1 counter", "haste"][k]);
            go(self, k);
        }
    }
    /// Spells of the type chosen for a permanent of p's cost less.
    pub(super) fn less_by_type(&self, p: u8, v: &View) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && m.chosen & v.types != 0).map(|m| self.def(m.card).r.less_type).sum()
    }
    /// The name of the side as which a card returns when it dies.
    pub(super) fn other_side(&self, card: CardId) -> &'static str {
        self.def(card).r.trig.iter().find_map(|t| match t.fx.first() { Some(Fx::Reborn { name }) => Some(name.as_str()), _ => None }).unwrap_or("land")
    }
    /// Lands that were creatures by earthbend come back, tapped.
    pub(super) fn earth_returns(&mut self) {
        while !self.earthed.is_empty() {
            let (card, o, p) = self.earthed.remove(0);
            if self.over || !self.pl[o as usize].alive || !self.pl[p as usize].alive { continue }
            let q = &mut self.pl[o as usize];
            let from = if let Some(k) = q.gy.iter().rposition(|&x| x == card) { q.gy.remove(k); Place::Graveyard } else if let Some(k) = q.gone.iter().rposition(|&x| x == card) { q.gone.remove(k); Place::Exile } else { continue };
            say!(self, "    {} returns tapped", self.def(card).name);
            self.place = Some(from);
            self.enter(card, o, p, 0, true, false, None);
        }
    }
    /// Coat of Arms: as many +1/+1 as there are others with a creature type in common, for each of them on the battlefield. Creatures that are alike in that are counted together.
    pub(super) fn coats(&mut self) {
        let n = self.bf.iter().filter(|m| !m.blank && self.def(m.card).r.coats).count() as i32;
        if n == 0 { return }
        let like = |a: &Perm, b: &Perm| a.card == b.card && a.subs == b.subs && a.csub == b.csub && a.lizard == b.lizard && (a.kw ^ b.kw) & CHANGELING == 0 && a.skin.is_none() && b.skin.is_none() && a.orig == b.orig;
        let mut kinds: Vec<(usize, i32)> = vec![];
        let mut of: Vec<(usize, usize)> = vec![];
        for i in 0..self.bf.len() {
            if self.bf[i].types & CREATURE == 0 { continue }
            let k = kinds.iter().position(|k| like(&self.bf[k.0], &self.bf[i])).unwrap_or_else(|| { kinds.push((i, 0)); kinds.len() - 1 });
            kinds[k].1 += 1;
            of.push((i, k));
        }
        let bonus: Vec<i32> = kinds.iter().map(|a| kinds.iter().filter(|b| self.kin(&self.bf[a.0], &self.bf[b.0])).map(|b| b.1).sum::<i32>() - self.kin(&self.bf[a.0], &self.bf[a.0]) as i32).collect();
        for (i, k) in of { self.bf[i].p += n * bonus[k]; self.bf[i].t += n * bonus[k] }
    }

    // ---- mana
    /// What tapping the permanent at i for mana gives p besides, by High Tide or a permanent of p's (Caged Sun, Badgermole Cub, Kinnan).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pour(&self, p: u8, i: usize, mask: &mut u8, n: &mut i32, same: &mut bool, each: bool, other: &mut Option<(u8, i32, i32)>, adds: &mut [u8; 8]) {
        let m = &self.bf[i];
        if self.tides > 0 && m.types & LAND != 0 && m.subs & self.db.island != 0 { adds[1] += self.tides.min(100) as u8 }
        for a in self.bf.iter().filter(|a| a.ctrl == p && !a.blank) {
            let Some((f, c)) = &self.def(a.card).r.tap_more else { continue };
            if !self.fits_at(f, i, p, a.id) { continue }
            match c {
                // one more of what it made: a second one of the same colour, or any of those that it makes together
                '=' => if each || *n > 1 && !*same && mask.count_ones() > 1 { adds[5] += 1 } else { *n += 1; *same |= mask.count_ones() > 1 },
                // only if it makes the chosen colour; a land with others may also make one of those, and no more
                'H' => {
                    let k = a.chosen;
                    if *mask & k == 0 { continue }
                    if each { adds[k.trailing_zeros().min(4) as usize] += 1; continue }
                    if *mask & !k != 0 {
                        if other.is_none() { *other = Some((*mask & !k, *n, 0)) }
                        *mask = k;
                    }
                    *n += 1;
                }
                c => if let Some(k) = COLORS.iter().position(|x| x == c) { adds[k] += 1 },
            }
        }
    }
    /// Does p get more mana for tapping something?
    pub(super) fn poured(&self, p: u8) -> bool { self.tides > 0 || self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.tap_more.is_some()) }
    /// How much more mana the permanent at i makes every turn because of that.
    pub(crate) fn pours_at(&self, i: usize) -> i32 {
        let p = self.bf[i].ctrl;
        let colors = self.def(self.bf[i].card).r.mana.iter().fold(0, |k, a| k | self.makes(p, a));
        self.bf.iter().filter(|a| a.ctrl == p && !a.blank && self.def(a.card).r.tap_more.as_ref().is_some_and(|(f, c)| self.fits_at(f, i, p, a.id) && (*c != 'H' || a.chosen & colors != 0))).count() as i32
    }

    // ---- searches
    /// The Opposition Agent that has p's searches: whose. The newest one.
    fn agent_of(&self, p: u8) -> Option<u8> { self.bf.iter().rev().find(|m| m.ctrl != p && !m.blank && self.def(m.card).r.agent).map(|m| m.ctrl) }
    /// This effect searches its player's library. True: somebody else did it for them, and it is over.
    pub(super) fn searches_now(&mut self, fx: &'static Fx, c: &Ctx) -> bool {
        let any = Filter::default();
        let creature = |lo: i32, hi: i32| Filter::try_from(format!("creature mv>={lo} mv<={hi}")).unwrap();
        let p = c.ctrl;
        let (f, n) = match fx {
            Fx::Search { f, n, .. } => (f.at(c.x).into_owned(), self.num(n, c)),
            Fx::Tutor { f, gy: false, .. } => (f.at(c.x).into_owned(), 1),
            Fx::Seek { f } | Fx::Fetch { f } | Fx::Bury { f } | Fx::FetchBest { f, .. } | Fx::FetchOrHand { f } => (f.at(c.x).into_owned(), 1),
            Fx::StackLibrary { f, max, .. } => (f.clone(), max.map_or(99, |m| m as i32)),
            Fx::FetchPair { f } => (f.clone(), 2),
            // (whoever would lose the search to somebody else takes a card from the graveyard, if there is one)
            Fx::Summon { f, gy: true } if self.agent_of(p).is_some() && self.pl[p as usize].gy.iter().any(|&k| self.fits(&f.at(c.x), &self.card_view(k, p), p, 0)) => return false,
            Fx::Summon { f, .. } => (f.at(c.x).into_owned(), 1),
            Fx::BuryMany { f, n } => (f.clone(), self.num(n, c)),
            Fx::SeekCast { .. } => (any, 1),
            Fx::Entomb => (any, 1),
            Fx::PartCards => (any, 2),
            Fx::Reunion => (creature(0, c.x), 1),
            Fx::Uncage => (creature(c.x, c.x), c.x),
            Fx::PairUp | Fx::FetchAura => (any, 1),
            _ => return false,
        };
        // (what a filter can't say: the cards that this search could find)
        let only: Option<Vec<CardId>> = match fx {
            Fx::PairUp => { let n = self.idx(c.it.id).map_or(c.it.p + c.it.t, |i| self.bf[i].p + self.bf[i].t); Some(self.pl[p as usize].library.iter().copied().filter(|&k| { let v = self.card_view(k, p); v.types & CREATURE != 0 && v.p + v.t == n }).collect()) }
            Fx::FetchAura => Some(self.idx(c.src.id).map_or(vec![], |i| self.fetchable(p, i, c.it.mv))),
            _ => None,
        };
        // (a basic of each kind that is found after the first: they share a land type)
        self.search_by(p, &f, only, n, matches!(fx, Fx::Search { alike: true, .. }), Some(c.src.card))
    }
    pub(super) fn searched(&mut self, p: u8, f: &Filter, n: i32, about: Option<CardId>) -> bool { self.search_by(p, f, None, n, false, about) }
    fn search_by(&mut self, p: u8, f: &Filter, only: Option<Vec<CardId>>, n: i32, alike: bool, about: Option<CardId>) -> bool {
        if n <= 0 || !self.pl[p as usize].alive { return false }
        let v = self.card_view(self.deck(p).commander, p);
        self.emit(Ev::Searched, v, p);
        let Some(q) = self.agent_of(p) else { return false };
        let open = f.0.is_empty() && only.is_none();
        self.before_search(p);
        say!(self, "    {} searches the library of {}", self.name(q), self.name(p));
        let mut kind = 0;
        for _ in 0..n {
            let mut all: Vec<CardId> = self.pl[p as usize].library[self.search_from(p)..].to_vec();
            all.sort_by_key(|&k| (&self.def(k).name, k));
            all.dedup();
            all.retain(|&k| only.as_ref().map_or_else(|| self.fits(f, &self.card_view(k, p), p, 0), |o| o.contains(&k)) && (kind == 0 || self.def(k).r.mana.iter().any(|m| mask_of(&m.c) & kind != 0)));
            if all.is_empty() { break }
            // the most useful one for whoever may play it, and then what its owner would miss most
            let best = |g: &Game| { let v = |k: CardId| { let d = g.def(k); g.want(q, k) + 0.3 * d.engine + 0.5 * g.combo_gain(p, k) + if d.types & LAND != 0 && g.lands(q) < 7 { 1.0 } else { 0.15 * d.mv.min(g.lands(q) + 2) as f32 } }; (0..all.len()).max_by(|&a, &b| v(all[a]).total_cmp(&v(all[b])).then(b.cmp(&a))) };
            let title = self.titled(q, || format!("{} searches: exile which card? You may play it.", self.name(p)));
            let Some(k) = self.choose_card(q, &title, about, !open, &all, best) else { break };
            if self.over { return true }
            let card = all[k];
            let l = &mut self.pl[p as usize].library;
            let at = l.iter().rposition(|&x| x == card).unwrap();
            l.remove(at);
            if alike { kind = self.def(card).r.mana.iter().fold(0, |a, m| a | mask_of(&m.c)) }
            say!(self, "    {} is exiled, {} may play it", self.def(card).name, self.name(q));
            self.pl[q as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: p, any: true, by: 0 });
        }
        self.shuffle_library(p);
        true
    }
    /// What a spell does as it resolves, or its permanent as it enters.
    pub(super) fn on_arrival(d: &'static Card) -> Vec<&'static Fx> {
        if d.types & PERMANENT == 0 { return crate::db::effects(&d.r).into_iter().flatten().collect() }
        d.r.trig.iter().filter(|t| matches!(t.on, Ev::EnterSelf | Ev::CastSelf)).flat_map(|t| &t.fx).collect()
    }
    /// p's spell or ability is about to resolve, and it searches or draws: creatures with flash that make something of that come first (Opposition Agent,
    /// Orcish Bowmasters, Archivist of Oghma).
    pub(super) fn spring(&mut self, p: u8, fxs: Vec<&'static Fx>) {
        let holds = |g: &Game, q: u8| g.pl[q as usize].hand.iter().any(|&c| !g.def(c).r.springs.is_empty());
        if self.over || self.split_second() || !self.opps(p).into_iter().any(|q| holds(self, q)) { return }
        let words = format!("{fxs:?}");
        let finds = ["Search {", "gy: false", "Seek {", "Fetch {", "FetchBest", "FetchPair", "FetchOrHand", "FetchAura", "StackLibrary", "Entomb", "PartCards", "Bury {", "Reunion", "Uncage", "PairUp", "Summon {", "BuryMany", "SeekCast"].iter().any(|w| words.contains(w));
        let draws = words.contains("Draw {") || words.contains("WheelAll") || words.contains("OfferWheel") || words.contains("DrawOne");
        if !finds && !draws { return }
        for q in self.opps(p) {
            loop {
                let of = |g: &Game| {
                    let h = &g.pl[q as usize].hand;
                    (0..h.len()).filter(|&k| match g.def(h[k]).r.springs.as_str() { "search" => finds, "draw" => draws, _ => false }).map(|k| Action::Cast(From::Hand(k), 0)).filter(|&a| g.legal(q, a)).collect::<Vec<_>>()
                };
                let acts = of(self);
                if acts.is_empty() { break }
                let a = if self.is_human(q) {
                    let Some(s) = self.stack.last().copied().map(|s| s.card).or(self.human.as_ref().and_then(|h| h.by).map(|b| b.0)) else { break };
                    let title = format!("{} {}", self.name(p), if finds { "is about to search their library" } else { "is about to draw cards" });
                    let Some(a) = self.human_answer(q, &title, Some(s), false, of, |_, acts| acts.get(1).copied().unwrap_or(Action::Pass)) else { break };
                    a
                } else {
                    // (worth it at once; what the others do with their cards is guessed)
                    let w = self.weights(q);
                    let base = self.score(q, &w);
                    let best = acts.into_iter().map(|a| { let mut g = self.probe(); g.act(q, a); (g.score(q, &w) - base, a) }).fold(None, |b: Option<(f32, Action)>, x| if b.is_none_or(|b| x.0 > b.0) { Some(x) } else { b }).unwrap();
                    if best.0 < SPRUNG - 1.5 { break }
                    best.1
                };
                say!(self, "  {} responds:", self.name(q));
                self.act(q, a);
                if self.over || !self.pl[p as usize].alive { return }
            }
        }
    }

    // ---- the pilot
    /// What a permanent that does nothing by itself is worth in the deck of its controller (`Rules::fed`).
    pub(crate) fn fed(&self, i: usize) -> f32 { self.deck(self.bf[i].ctrl).fed.get(self.bf[i].card as usize).copied().unwrap_or(0.0) }
    /// What `own` counts besides.
    pub(crate) fn events_value(&self, p: u8) -> f32 {
        // five Treasures for something big (Magda): not to be spent on little things
        let hoards = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).any(|m| self.def(m.card).r.act.iter().any(|a| matches!(&a.sac_f, Some(FNum { n: Num::Lit(5), .. }))));
        if !hoards { return 0.0 }
        HOARD * self.bf.iter().filter(|m| m.ctrl == p && m.card == self.db.treasure).count().min(5) as f32
    }

    // ---- effects
    pub(super) fn apply_events(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::Earthbend { n } => {
                let n = self.num(n, c);
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & LAND != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                // one that already is a creature, else one that can attack at once and makes little
                let best = |g: &Game| of(g).into_iter().max_by(|&a, &b| {
                    let v = |i: usize| { let m = &g.bf[i]; (if m.earth.is_some() { 3.0 } else { 0.0 }) + if m.tapped { 0.0 } else { 1.0 } - g.mana_at(i) as f32 - 0.2 * g.def(m.card).engine - if m.attached != 0 { 1.0 } else { 0.0 } };
                    v(a).total_cmp(&v(b)).then(b.cmp(&a))
                });
                let Some(i) = self.choose_perm(me, "Earthbend which land?", about, false, of, best) else { self.pl[me as usize].no_target = true; return };
                let id = self.bf[i].id;
                say!(self, "    earthbends {} with {n}", self.def(self.bf[i].card).name);
                self.bf[i].shapes.push(blocks::Shape { types: CREATURE, kw: HASTE, pt: Some([0, 0]), lasting: true, ..Default::default() });
                self.bf[i].earth = Some(me);
                self.add_counters(i, n);
                self.refresh();
                if let Some(i) = self.idx(id) { c.it = self.view(i) }
            }
            Fx::Guise { kw, to } => {
                let ids = self.aim_perms("Which # gets it until your next turn?", to, c);
                for id in ids { if let Some(i) = self.idx(id) { let had = if self.bf[i].guise.1 == me { self.bf[i].guise.0 } else { 0 }; self.bf[i].guise = (had | kw.0, me) } }
            }
            Fx::KeepKinds => {
                let mut gone = vec![];
                for q in self.by_turn(self.opps(me)) {
                    let mut kept: Vec<u32> = vec![];
                    for (t, word) in [(ARTIFACT, "artifact"), (CREATURE, "creature"), (ENCHANTMENT, "enchantment"), (LAND, "land"), (PLANESWALKER, "planeswalker")] {
                        let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & t != 0).collect::<Vec<_>>();
                        let best = |g: &Game| of(g).into_iter().max_by(|&a, &b| { let v = |i: usize| if kept.contains(&g.bf[i].id) { -1.0 } else { g.perm_value(i) }; v(a).total_cmp(&v(b)) });
                        let title = self.titled(q, || format!("Keep which {word}?"));
                        if let Some(i) = self.choose_perm(q, &title, about, false, of, best) { kept.push(self.bf[i].id) }
                        if self.over { return }
                    }
                    let mine: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && !kept.contains(&self.bf[i].id) && self.sacrificable(i)).map(|i| self.bf[i].id).collect();
                    say!(self, "    {} sacrifices {} permanents", self.name(q), mine.len());
                    gone.extend(mine);
                }
                self.go_together(&gone, How::Sacrifice, true);
            }
            Fx::Forfeit { f } => {
                let src = c.src.id;
                if self.idx(src).is_none() { return }
                let mut ids = self.fodder(me, &FNum { f: f.clone(), n: Num::Lit(1) }, src);
                if !self.is_human(me) {
                    // (of equal ones the colour that is there most often)
                    let same = |id: u32| { let i = self.idx(id).unwrap(); self.bf.iter().filter(|m| m.ctrl == me && m.card == self.bf[i].card).count() };
                    ids.sort_by(|&a, &b| { let v = |x: u32| self.perm_value(self.idx(x).unwrap()); v(a).total_cmp(&v(b)).then(same(b).cmp(&same(a))) });
                    ids.dedup_by_key(|x| self.bf[self.idx(*x).unwrap()].card);
                    ids.truncate(4);
                }
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(ids.get(k).copied().unwrap_or(src)) { g.sacrificed(i); };
                let title = self.titled(me, || format!("Sacrifice which one? (If none: {}.)", self.def(c.src.card).name));
                let k = self.ask_each(me, &title, about, ids.len() + 1, |_, k| or_none(ids.get(k).map(|&x| Pick::Perm(x))), go);
                go(self, k);
            }
            Fx::Ping { n } => {
                let (n, src) = (self.num(n, c), c.src);
                if c.n == 0 { say!(self, "    {n} damage to {}", self.name(c.that)); self.dmg_player(c.that, n, &src, false) } else if let Some(i) = self.idx(c.n as u32) { say!(self, "    {n} damage to {}", self.def(self.bf[i].card).name); self.dmg_perm(i, n, &src) }
            }
            Fx::Harvest { n } => {
                let n = self.num(n, c);
                let Some(i) = self.idx(c.src.id) else { return };
                if n <= 0 || self.bf[i].ticks > 0 { return }
                // (one card now, or more with a later trigger of this turn: after the attack)
                let more = |g: &Game| g.active == me && g.phase != Phase::Main2 && !g.end_step && g.depth == 0 && g.bf.iter().any(|m| m.ctrl == me && !m.blank && g.def(m.card).r.trig.iter().any(|t| matches!(t.on, Ev::Combat | Ev::Attack | Ev::AttackSelf | Ev::Hit | Ev::HitSelf | Ev::AttackGroup) && format!("{:?}", t.fx).contains("Counters {")));
                let title = self.titled(me, || format!("Draw {n}? (Only once each turn.)"));
                if !self.choose_may(me, &title, about, |g| g.pl[me as usize].library.len() as i32 > n + 5 && (n > 1 || !more(g))) { return }
                if let Some(i) = self.idx(c.src.id) { self.bf[i].ticks = 1 }
                say!(self, "    draws {n}");
                self.draw(me, n);
            }
            Fx::Tide => { say!(self, "    Islands make {{U}} more until end of turn"); self.tides += 1 }
            Fx::AddMix { n, c: of } => {
                let n = self.num(n, c).min(60);
                if n <= 0 { return }
                let of: Vec<usize> = COLORS.iter().enumerate().filter(|(_, k)| of.contains(**k)).map(|x| x.0).collect();
                // (the first colour's share)
                let need = |g: &Game, k: usize| g.pl[me as usize].hand.iter().copied().chain(g.at_home(me).map(|x| x.1)).map(|h| g.def(h).cost.c[k] as i32).max().unwrap_or(0) - g.pl[me as usize].pool[k];
                let hint = |g: &Game| {
                    let (a, b) = (need(g, of[0]).max(0), need(g, of[1]).max(0));
                    (if a + b >= n { if a + b == 0 { n / 2 } else { (n * a + (a + b) / 2) / (a + b) } } else { a + (n - a - b) / 2 }).clamp(0, n) as usize
                };
                let nums: Vec<i32> = (0..=n).collect();
                let title = self.titled(me, || format!("{n} mana: how many of them {}?", ["white", "blue", "black", "red", "green"][of[0]]));
                let k = self.choose_number(me, &title, about, &nums, hint) as i32;
                self.pl[me as usize].pool[of[0]] += k;
                self.pl[me as usize].pool[of[1]] += n - k;
                say!(self, "    adds {n} mana");
            }
            _ => unreachable!(),
        }
    }
}
// ==== playing from the library and the graveyard, searching, returning (all of it goes by `any.zones`)
/// What a permanent keeps for these rules.
#[derive(Clone, Copy, Debug, Default)]
pub struct Zoned {
    /// the types for which its `each` permit was used this turn
    spent: u8,
    /// ... and by their number its other permits that count for one card each turn
    done: u8,
    /// (an Aura with `grave`) its trigger has resolved: from now on it goes when it enchants nothing
    held: bool,
    /// sacrificed at the beginning of the next cleanup step
    pub(super) brief: bool,
    /// whose Aura with `ghost` was on it as it left
    ghost: Option<u8>,
    /// it has looked at the top of the library this turn (`Fx::LookOver`)
    looked: bool,
}
/// A way to cast a card from the graveyard or from the top of the library. `rule`: what a permanent (`by`) or an effect allows; None: what the card itself
/// allows, or an older rule (flashback, `cast_top`...).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Way {
    by: u32,
    pub(super) rule: Option<&'static Permit>,
}
/// An effect allows it for this turn, at its usual cost.
static OPEN: Permit = Permit { top: false, lands: false, f: None, life: false, exile: 0, land: false, each: false, once: false, mine: false };
static WIN: Fx = Fx::WinGame;
/// So many cards have to stay in the library for whoever mills or lays cards aside without need.
const RESERVE: usize = 15;
/// Life that Necropotence never touches, on top of what the table can deal in a round.
const FLOOR: i32 = 6;

impl Game {
    // ---- which cards, and how
    fn permits(&self, p: u8, top: bool) -> impl Iterator<Item = (&Perm, &'static Permit)> {
        self.rare(PERMITS).filter(move |m| m.ctrl == p).flat_map(|m| self.def(m.card).r.permits.iter().enumerate().filter(|(k, r)| !(r.once && m.zoned.done >> k & 1 == 1)).map(move |(_, r)| (m, r))).filter(move |(_, r)| r.top == top && (!r.mine || self.active == p))
    }
    /// p knows the top card of the library, or everybody does.
    pub(super) fn sees_top(&self, p: u8) -> bool { self.rare(PERMITS).any(|m| m.ctrl == p && self.def(m.card).r.permits.iter().any(|r| r.top)) }
    /// (rules from before) it may be played from the top of the library
    fn old_top(&self, p: u8, card: CardId) -> bool {
        self.rare(CAST_TOP).any(|m| m.ctrl == p && self.def(m.card).r.cast_top.as_ref().is_some_and(|f| self.fits(f, &self.card_view(card, p), p, 0))) || self.any.bloom && self.from_the_top(p)
    }
    /// Every way in which p may cast this card from there now, whatever it costs in mana. `x`: None while it isn't chosen.
    pub(crate) fn roads(&self, p: u8, card: CardId, f: From, x: Option<i32>) -> Vec<Way> {
        let (d, q, top) = (self.def(card), &self.pl[p as usize], f == From::Top);
        if d.types & LAND != 0 { return vec![] }
        let mut out = vec![];
        if if top { self.old_top(p, card) } else { self.own_gy(p, card) } { out.push(Way { by: 0, rule: None }) }
        if !top && q.opened.contains(&card) { out.push(Way { by: 0, rule: Some(&OPEN) }) }
        let v = self.view_from(card, p, f);
        // (X counts for the mana value of a spell)
        let more = if d.cost.x == 0 { 0 } else { x.map_or(40, |x| x.max(0)) * d.cost.x as i32 };
        let other = x.is_some_and(|x| x == 1 && d.r.other.as_ref().is_some_and(|k| !k.besides) || x == SNEAK || x == MUTATE);
        for (m, r) in self.permits(p, top) {
            let Some(g) = &r.f else { continue };
            if !self.fits(g, &v, p, m.id) && !(more > 0 && !r.life && self.fits(g, &View { mv: v.mv + more, ..v }, p, m.id)) { continue }
            if r.each && d.types & PERMANENT & !LAND & !m.zoned.spent == 0 { continue }
            // (another cost than the mana cost: no other one besides)
            if (r.life || r.exile > 0) && other || r.life && (q.life < d.mv || d.mv > 0 && (q.fixed.is_some() || q.aegis.is_some())) { continue }
            if r.exile > 0 && q.gy.len() as i32 <= r.exile || r.land && !q.hand.iter().any(|&h| self.def(h).types & LAND != 0) { continue }
            out.push(Way { by: m.id, rule: Some(r) });
        }
        // what costs nothing special first, life last
        if out.len() > 1 { out.sort_by_key(|w| w.rule.map_or(2 * d.r.flashback.is_some() as i32, |r| r.each as i32 + 2 * r.once as i32 + 3 * r.land as i32 + 4 * (r.exile > 0) as i32 + 8 * r.life as i32)) }
        out
    }
    fn pays_road(&self, p: u8, card: CardId, f: From, x: i32, w: Way) -> bool {
        let was = self.via.replace(Some(w));
        let ok = self.can_pay(p, &self.spell_cost(p, card, f, x), Some(&self.view_from(card, p, f)), self.spared_for(p, card, f, x));
        self.via.set(was);
        ok
    }
    /// The way that is taken: the one being tried or paid for, else the first that can be paid for, else the first.
    pub(super) fn way(&self, p: u8, card: CardId, f: From, x: i32) -> Option<Way> {
        if let Some(w) = self.via.get() { return Some(w) }
        let all = self.roads(p, card, f, Some(x));
        if all.len() < 2 { return all.first().copied() }
        all.iter().copied().find(|&w| self.pays_road(p, card, f, x, w)).or(all.first().copied())
    }
    /// The same for a card that is cast now: a person chooses, if the ways differ.
    pub(super) fn pick_road(&mut self, p: u8, card: CardId, f: From, x: i32) -> Option<Way> {
        let first = self.way(p, card, f, x);
        if !self.is_human(p) { return first }
        let mut all: Vec<Way> = self.roads(p, card, f, Some(x)).into_iter().filter(|&w| self.pays_road(p, card, f, x, w)).collect();
        let kind = |w: &Way| w.rule.map(|r| (r.life, r.exile, r.land, r.each, r.once));
        let mut seen = vec![];
        all.retain(|w| { let k = kind(w); !seen.contains(&k) && { seen.push(k); true } });
        if all.len() < 2 { return all.first().copied().or(first) }
        let show = |g: &Game, k: usize| Pick::Text(match all[k].rule {
            None => "Its own way".into(),
            Some(r) if r.life => format!("{} life instead of its mana cost", g.def(card).mv),
            Some(r) if r.exile > 0 => format!("Its mana cost, and {} other cards of your graveyard exiled", r.exile),
            Some(r) if r.land => "Its cost, and a land card discarded".into(),
            Some(r) if r.each || r.once => "Its cost, as the one card that this allows each turn".into(),
            Some(_) => "Its cost".into(),
        });
        let k = self.ask_by(p, "How do you cast it?", Some(card), all.len(), show, |_| 0);
        Some(all[k])
    }
    /// Some rule lets p play this card of the graveyard, as a land or as a spell.
    pub(super) fn lets_out(&self, p: u8, card: CardId) -> bool {
        let d = self.def(card);
        (d.types & LAND != 0 || d.back.is_some()) && self.land_way(p, card, From::Gy(0)).is_some() || d.types & LAND == 0 && !self.roads(p, card, From::Gy(0), None).is_empty()
    }
    /// What lets p play this card from there as a land.
    pub(crate) fn land_way(&self, p: u8, card: CardId, f: From) -> Option<Way> {
        let top = f == From::Top;
        if top && self.old_top(p, card) { return Some(Way { by: 0, rule: None }) }
        self.permits(p, top).filter(|(m, r)| r.lands && !(r.each && m.zoned.spent & LAND != 0)).min_by_key(|x| x.1.each as u8 + 2 * x.1.once as u8).map(|(m, r)| Way { by: m.id, rule: Some(r) })
    }
    pub(super) fn land_used(&mut self, p: u8, f: From) {
        let Some(w) = self.from_card(p, f).and_then(|c| self.land_way(p, c, f)) else { return };
        if let (true, Some(i)) = (w.rule.is_some_and(|r| r.each), self.idx(w.by)) { self.bf[i].zoned.spent |= LAND }
        self.once_used(w);
    }
    fn once_used(&mut self, w: Way) {
        let (Some(i), Some(r)) = (self.idx(w.by), w.rule.filter(|r| r.once)) else { return };
        if let Some(k) = self.def(self.bf[i].card).r.permits.iter().position(|x| std::ptr::eq(x, r)) { self.bf[i].zoned.done |= 1 << k }
    }
    /// The card is on its way: what that uses up.
    pub(super) fn way_used(&mut self, p: u8, card: CardId, w: Way) {
        if let Some(k) = self.pl[p as usize].opened.iter().position(|&x| x == card) { self.pl[p as usize].opened.remove(k); }
        self.once_used(w);
        let (Some(i), true) = (self.idx(w.by), w.rule.is_some_and(|r| r.each)) else { return };
        const NAMES: [(u8, &str); 4] = [(CREATURE, "Creature"), (ARTIFACT, "Artifact"), (ENCHANTMENT, "Enchantment"), (PLANESWALKER, "Planeswalker")];
        let free = self.def(card).types & !self.bf[i].zoned.spent;
        let of: Vec<(u8, &str)> = NAMES.into_iter().filter(|t| free & t.0 != 0).collect();
        // (the type that the other cards there need least)
        let need = |g: &Game, t: u8| g.pl[p as usize].gy.iter().filter(|&&k| g.def(k).types & t != 0).count();
        let k = if of.len() < 2 { 0 } else { self.ask_by(p, "It is this turn's card of which type?", Some(card), of.len(), |_, k| Pick::Text(of[k].1.into()), |g| (0..of.len()).min_by_key(|&k| need(g, of[k].0)).unwrap()) };
        if let (Some(t), Some(i)) = (of.get(k), self.idx(w.by)) { self.bf[i].zoned.spent |= t.0 }
    }
    /// What such a way costs besides mana (a land card is discarded in `act`).
    pub(super) fn pay_road(&mut self, p: u8, card: CardId, r: &'static Permit) {
        if r.life {
            let n = self.def(card).mv;
            say!(self, "    {} pays {n} life", self.name(p));
            self.lose_life(p, n);
        }
        if r.exile > 0 { self.exile_from_gy(p, &FNum { f: Filter::default(), n: Num::Lit(r.exile) }, r.exile as usize, card) }
    }
    /// Harmonize: the creature that is tapped, and how much less the spell costs. `g`: its generic mana.
    pub(super) fn harmonizer(&self, p: u8, g: i32) -> Option<(u32, i32)> {
        // the smallest that is enough, else the biggest; one that can't attack any more this turn before one that can
        let home = |m: &Perm| !(self.active == p && self.attack_ahead() && self.can_attack(m));
        self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0 && !m.tapped && m.p > 0).map(|m| (m.p.min(g), home(m), -m.p, m.id)).max().filter(|m| m.0 > 0).map(|m| (m.3, m.0))
    }
    /// ... for a spell that is cast for this.
    pub(super) fn harmony(&mut self, p: u8, card: CardId, x: i32, cost: &Cost) -> Option<u32> {
        let k = self.def(card).r.harmonize?;
        let (id, n) = self.harmonizer(p, k.g as i32 + k.x as i32 * x)?;
        if !self.is_human(p) || cost.g > 0 && n == 0 { return Some(id) }
        let of = |g: &Game| (0..g.bf.len()).filter(|&i| { let m = &g.bf[i]; m.ctrl == p && m.types & CREATURE != 0 && !m.tapped && m.p >= n }).collect::<Vec<_>>();
        self.choose_perm(p, "Harmonize: tap which creature?", Some(card), false, of, |g| g.idx(id)).map(|i| self.bf[i].id)
    }
    /// What can't pay for this spell, because it is used for it otherwise.
    pub(super) fn spared_for(&self, p: u8, card: CardId, f: From, x: i32) -> u32 {
        if self.any.zones && matches!(f, From::Gy(_)) {
            if let (Some(k), None) = (&self.def(card).r.harmonize, self.via.get().or_else(|| self.roads(p, card, f, Some(x)).first().copied()).and_then(|w| w.rule)) { if let Some(h) = self.harmonizer(p, k.g as i32 + k.x as i32 * x) { return h.0 } }
        }
        self.spared(p, card, x)
    }
    /// The mana that p's permanents that aren't lands make together, tapped or not.
    pub(super) fn rock_mana(&self, p: u8) -> i32 {
        (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl == p && m.types & LAND == 0 && !m.blank && (m.types & CREATURE == 0 || !m.sick || m.kw & HASTE != 0) && m.kw & CANT_UNTAP == 0 && !self.def(m.card).once }).map(|i| self.mana_at(i)).sum()
    }

    // ---- turns
    pub(super) fn zones_turn(&mut self) {
        for q in &mut self.pl { q.fresh.clear(); q.opened.clear(); q.sealed = false }
        for m in &mut self.bf { (m.zoned.spent, m.zoned.done, m.zoned.looked) = (0, 0, false) }
    }
    pub(super) fn no_draw_step(&self, p: u8) -> bool { self.has(p, |r| r.no_draw_step) }
    /// The cards that Necropotence laid aside come to hand.
    pub(super) fn laid_to_hand(&mut self, p: u8) {
        if self.pl[p as usize].laid.is_empty() || !self.pl[p as usize].alive { return }
        let cards = std::mem::take(&mut self.pl[p as usize].laid);
        say!(self, "    {} takes {} cards that were laid aside", self.name(p), cards.len());
        self.pl[p as usize].hand.extend(cards);
    }
    /// The cleanup step: Necromancy that was cast as an instant.
    pub(super) fn cleanup_goes(&mut self) {
        while let Some(i) = self.bf.iter().position(|m| m.zoned.brief) {
            self.bf[i].zoned.brief = false;
            say!(self, "    Sacrifice {}", self.def(self.bf[i].card).name);
            self.leave(i, How::Sacrifice);
        }
    }
    /// The end of the active player's turn, just before the end step: a pilot with Necropotence fills its hand, as far as its life allows.
    pub(super) fn lay_cards(&mut self, p: u8) {
        if self.over || !self.pl[p as usize].alive || self.is_human(p) { return }
        let Some((id, k)) = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).find_map(|m| self.def(m.card).r.act.iter().position(|a| matches!(a.fx.first(), Some(Fx::Lay))).map(|k| (m.id, k as u8))) else { return };
        let q = &self.pl[p as usize];
        let most = 7usize.saturating_sub(q.hand.len() + q.laid.len()).min(q.library.len().saturating_sub(RESERVE)) as i32;
        // what one round of the others can take, half of it if they have each other as well
        let foe: i32 = self.opps(p).into_iter().map(|q| self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0 && m.kw & CANT_ATTACK == 0).map(|m| m.p.max(0)).sum::<i32>()).sum();
        let n = most.min(q.life - FLOOR - foe / 2);
        let w = self.weights(p);
        let mut best = (self.score(p, &w), 0);
        for n in 1..=n {
            let mut g = self.probe();
            g.pl[p as usize].life -= n;
            for _ in 0..n { if let Some(c) = g.pop_top(p) { g.pl[p as usize].laid.push(c) } }
            let v = g.score(p, &w);
            if v > best.0 { best = (v, n) }
        }
        for _ in 0..best.1 { if self.over || !self.legal(p, Action::Ability(id, k, 0)) { return } self.act(p, Action::Ability(id, k, 0)) }
    }

    /// Drawing so many cards doesn't cost p too much life (Sheoldred on the other side).
    fn draws_safely(&self, p: u8, n: i32) -> bool {
        if self.depth > 1 { return true }
        let life = self.pl[p as usize].life;
        let mut g = self.probe();
        g.draw(p, n);
        g.settle();
        let q = &g.pl[p as usize];
        q.alive && (q.life >= life || q.life > 12 && life - q.life < 4)
    }

    // ---- dredge
    /// Instead of drawing a card p may mill some and take another one back.
    pub(super) fn dredged(&mut self, p: u8) -> bool {
        let q = &self.pl[p as usize];
        if q.gy.is_empty() { return false }
        let lands = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.dredge_lands).max().unwrap_or(0);
        let mut of: Vec<(CardId, i32)> = q.gy.iter().flat_map(|&c| { let d = self.def(c); [(c, d.r.dredge), (c, if d.types & LAND != 0 { lands } else { 0 })] }).filter(|x| x.1 > 0 && x.1 as usize <= q.library.len()).collect();
        if of.is_empty() { return false }
        of.sort();
        of.dedup();
        let best = |g: &Game| {
            let q = &g.pl[p as usize];
            let held = q.hand.iter().filter(|&&c| g.def(c).types & LAND != 0).count() as i32;
            let there = g.lands(p) + held;
            let fallow = q.gy.iter().filter(|&&c| g.def(c).types & LAND != 0).count() as i32;
            let v = |c: CardId, n: i32| {
                let d = g.def(c);
                if q.library.len() < RESERVE + 10 + n as usize { return -1.0 }
                // lands from the graveyard while lands are wanted, anything else by what it is worth in hand
                let loam = d.r.spell.iter().any(|f| matches!(f, Fx::Recover { f, .. } if f.0.iter().all(|f| f.types & LAND != 0)));
                let own = if loam { if held > 0 && there > 5 { 0.5 } else { 0.8 * fallow.min(3) as f32 } } else if d.types & LAND != 0 { if held == 0 && there < 8 { 2.3 } else { 0.4 } } else { g.want(p, c) };
                own + 0.1 * n as f32 * (g.opens_grave(p) as i32 as f32)
            };
            of.iter().map(|&(c, n)| v(c, n)).enumerate().fold((2.0, of.len()), |b, x| if x.1 > b.0 { (x.1, x.0) } else { b }).1
        };
        let k = self.ask_by(p, "Dredge instead of drawing a card?", None, of.len() + 1, |_, k| of.get(k).map_or(Pick::Text("Draw a card".into()), |x| Pick::Card(x.0).with(format!("milling {}", x.1))), best);
        let Some(&(card, n)) = of.get(k) else { return false };
        say!(self, "    dredges {}: {n} cards into the graveyard", self.def(card).name);
        for _ in 0..n { if let Some(c) = self.pop_top(p) { self.to_gy(p, c) } }
        let q = &mut self.pl[p as usize];
        if let Some(k) = q.gy.iter().position(|&c| c == card) { q.gy.remove(k); q.hand.push(card) }
        true
    }
    /// p makes something of the cards in the graveyard.
    fn opens_grave(&self, p: u8) -> bool { self.permits(p, false).next().is_some() || self.pl[p as usize].hand.iter().any(|&c| self.def(c).raiser) }

    // ---- Auras on creatures from the graveyard, and those that bring one back
    /// "Enchant creature or planeswalker you control" without a creature to enchant: the best other permanent.
    pub(crate) fn other_bearer(&self, p: u8, q: &Equip, id: u32) -> Option<usize> {
        let of = |t: u8| (0..self.bf.len()).filter(move |&i| (self.bf[i].types & CREATURE != 0) == (t != 0) && self.targetable(i, p) && self.bf[i].id != id && self.fits(q.aura.as_ref().unwrap(), &self.view(i), p, id));
        if of(1).next().is_some() { return None }
        let best = of(0).max_by(|&a, &b| self.perm_value(a).total_cmp(&self.perm_value(b)));
        best
    }
    /// Its trigger is still to resolve: it stays without anything to enchant.
    pub(super) fn still_haunts(&self, i: usize) -> bool { !self.bf[i].zoned.held && self.def(self.bf[i].card).r.equip.as_ref().is_some_and(|q| q.grave) }
    pub(super) fn mark_ghosts(&mut self, ids: &[u32]) {
        for a in 0..self.bf.len() {
            let m = &self.bf[a];
            if m.attached == 0 || m.blank || !self.def(m.card).r.ghost || !ids.contains(&m.attached) { continue }
            let (on, p) = (m.attached, m.ctrl);
            if let Some(i) = self.idx(on) { self.bf[i].zoned.ghost = Some(p) }
        }
    }
    /// A permanent leaves: does an Aura bring it back? (True: a commander that stays where it goes, because of that.)
    pub(super) fn ghost_takes(&mut self, m: &Perm, how: How) -> bool {
        if !matches!(how, How::Destroy | How::Sacrifice | How::Exile | How::ExileUntil) { return false }
        let Some(p) = m.zoned.ghost.or_else(|| self.bf.iter().find(|a| a.attached == m.id && !a.blank && self.def(a.card).r.ghost).map(|a| a.ctrl)) else { return false };
        let card = m.real();
        if self.is_commander(m) && !(p == m.owner && self.choose_may(p, "Leave your commander there, so that the Aura brings it back? (Else it goes to the command zone.)", Some(card), |_| true)) { return false }
        self.ghosts.push((card, m.owner, p));
        true
    }
    pub(super) fn ghosts_return(&mut self) {
        while !self.ghosts.is_empty() {
            let (card, o, p) = self.ghosts.remove(0);
            if self.over || !self.pl[o as usize].alive || !self.pl[p as usize].alive { continue }
            let q = &mut self.pl[o as usize];
            let from = if let Some(k) = q.gy.iter().rposition(|&x| x == card) { q.gy.remove(k); Place::Graveyard } else if let Some(k) = q.gone.iter().rposition(|&x| x == card) { q.gone.remove(k); Place::Exile }
                else if let Some((i, k)) = self.bf.iter().enumerate().find_map(|(i, m)| m.exiled.iter().position(|&x| x == (card, o)).map(|k| (i, k))) { self.bf[i].exiled.remove(k); Place::Exile } else { continue };
            say!(self, "    {} returns", self.def(card).name);
            self.place = Some(from);
            self.enter(card, o, p, 0, false, false, None);
        }
    }

    // ---- the pilot
    /// What `own` counts besides: cards that are on their way or can be played from elsewhere, a graveyard that can be used, a library that is empty.
    pub(crate) fn zones_value(&self, p: u8) -> f32 {
        let q = &self.pl[p as usize];
        let mut v = 0.0;
        for k in 0..q.laid.len() { v += if q.hand.len() + k < 7 { 1.7 } else { 0.1 } }
        let mine = self.active == p && !self.end_step;
        if mine { for &c in &q.opened { if let Some(k) = q.gy.iter().position(|&x| x == c) { if [0, 1].iter().any(|&x| self.legal(p, Action::Cast(From::Gy(k), x))) { v += 1.5 + 0.2 * self.def(c).mv as f32 } } } }
        let empty = q.library.is_empty();
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            let r = &self.def(m.card).r;
            if m.zoned.looked && !self.top_playable(p) { v += 0.5 }
            // (an artifact that wears out: worth nothing without its counters)
            if r.charges.is_some() && m.charge <= 0 && r.act.iter().any(|a| a.charge > 0 && matches!(a.fx.first(), Some(Fx::Tutor { .. }))) { v -= self.def(m.card).engine }
            if r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Harness))) && m.charge > 0 && q.gy.iter().any(|&c| self.def(c).types & CREATURE != 0) { v += 5.0 }
            if let Some(k) = m.hidden { if r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::CastEngraved))) && self.playable_free(p, k) { v += 2.0 } }
        }
        if self.sees_top(p) && self.top_known(p) && self.top_playable(p) { v += 0.9 }
        // (Underworld Breach: only what it brings this turn)
        if mine && self.permits(p, false).any(|x| x.1.exile > 0) {
            let (mut mana, mut n) = (self.mana_available(p), q.gy.len() as i32);
            let mut all: Vec<i32> = q.gy.iter().filter(|&&c| self.def(c).types & LAND == 0 && !self.def(c).copier).map(|&c| self.def(c).mv).collect();
            all.sort_by_key(|x| -x);
            for k in all { if k <= mana && n > 3 { v += 0.6 + 0.4 * k as f32; mana -= k; n -= 4 } }
        }
        // creature cards in the graveyard, with something at hand that returns them
        let raisers = q.hand.iter().filter(|&&c| self.def(c).raiser).count() + self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).raiser && self.def(m.card).types & LAND == 0).count();
        let r = raisers.min(2) as f32 + self.deck(p).recursion.min(0.5);
        if r > 0.0 {
            let mut all: Vec<f32> = q.gy.iter().filter(|&&c| self.def(c).types & CREATURE != 0).map(|&c| self.card_worth(c).min(14.0)).collect();
            all.sort_by(|a, b| b.total_cmp(a));
            v += 0.35 * all.iter().enumerate().map(|(k, x)| x * (r - k as f32).clamp(0.0, 1.0)).sum::<f32>();
        }
        if empty { v += if !self.has(p, |r| r.wins_empty) { -100.0 } else if self.own_turn_next(p) { 300.0 } else { 40.0 } }
        v
    }
    /// p could play the top card of the library now.
    fn top_playable(&self, p: u8) -> bool {
        let Some(&c) = self.pl[p as usize].library.last() else { return false };
        if self.def(c).types & LAND != 0 { return self.pl[p as usize].land_drops > 0 && self.active == p && self.land_way(p, c, From::Top).is_some() }
        self.roads(p, c, From::Top, None).into_iter().any(|w| self.pays_road(p, c, From::Top, if self.def(c).cost.x > 0 { 1 } else { self.def(c).plain_x() }, w))
    }
    /// An Oracle that wins with an empty library, or its partner, is still to come.
    fn waits_for_partner(&self, p: u8, other: impl Fn(&Card) -> bool) -> bool {
        let q = &self.pl[p as usize];
        q.library.iter().chain(&q.hand).any(|&c| other(self.def(c)))
    }
    /// Plays that a pilot leaves for the right moment.
    pub(crate) fn zones_waits(&self, p: u8, a: Action) -> bool {
        match a {
            Action::Cast(f, _) | Action::At(f, ..) => {
                let Some(c) = self.from_card(p, f) else { return false };
                let d = self.def(c);
                // (as an instant it is there for a moment only)
                if d.r.equip.as_ref().is_some_and(|q| q.grave) && !(self.active == p && self.phase != Phase::Combat && !self.aside && self.stack.is_empty()) { return true }
                let maniac = self.has(p, |r| r.wins_empty);
                // an Isochron Scepter with nothing for it
                if d.r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Engrave { .. }))) { return !self.pl[p as usize].hand.iter().any(|&h| self.worth_engraving(p, h)) }
                // the whole library goes: only for somebody who wins with that (with an Oracle: `empty_first`)
                if d.r.spell.iter().any(|x| matches!(x, Fx::Consult)) { return !(maniac && self.own_turn_next(p)) }
                if d.r.spell.iter().any(|x| matches!(x, Fx::TaintedPact)) { return !(maniac && self.own_turn_next(p)) && self.waits_for_partner(p, wins_on_empty) }
                if wins_on_empty(d) && d.r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Devout))) {
                    let q = &self.pl[p as usize];
                    let now = q.library.len() as i32 <= self.devotion(p, 1) + d.cost.c[1] as i32 || q.hand.iter().any(|&h| empties(self.def(h)) && self.can_pay(p, &bloom::both(d.cost, self.def(h).cost), None, 0));
                    return !now && self.lands(p) < 9 && self.waits_for_partner(p, empties);
                }
                false
            }
            Action::Ability(id, k, _) => {
                let Some(i) = self.idx(id) else { return false };
                let Some(x) = self.act_at(i, k) else { return false };
                match x.fx.first() {
                    // at the end of its own turn, `lay_cards`
                    Some(Fx::Lay) => true,
                    Some(Fx::LookOver { .. }) => self.bf[i].zoned.looked || !(self.own_turn_next(p) || self.active == p && self.sees_top(p) && !self.top_playable(p)),
                    // it goes on the library: only if it can be cast from there again
                    Some(Fx::TopOff) => !(self.active == p && !self.roads(p, self.bf[i].card, From::Top, Some(1)).is_empty()),
                    Some(Fx::ExileTop) => self.pl[p as usize].library.len() < RESERVE || self.top_playable(p),
                    Some(Fx::CastEngraved) => self.bf[i].hidden.is_none() || self.engraved_counter(&self.bf[i]).is_some(),
                    _ => false,
                }
            }
            _ => false,
        }
    }
    /// p casts this, and that wins the game or may well do so: whoever can counter it does. (What everybody knows: the cards of the deck, not those in hand.)
    pub(crate) fn about_to_win(&self, p: u8, card: CardId) -> bool {
        let (d, q) = (self.def(card), &self.pl[p as usize]);
        if d.r.seventh { return q.approaches >= 1 }
        if !d.r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Devout))) { return false }
        q.library.len() as i32 <= self.devotion(p, 1) + d.cost.c[1] as i32 || !q.hand.is_empty() && self.mana_available(p) >= 1 && self.waits_for_partner(p, empties)
    }
    /// The Oracle's trigger waits: p may empty the library first.
    fn empty_first(&mut self, p: u8, src: &View) {
        if self.is_human(p) {
            for _ in 0..10 {
                let of = |g: &Game| g.actions_of(p, true, true);
                if of(self).is_empty() { return }
                let title = self.titled(p, || format!("{} has triggered: anything before that resolves?", self.def(src.card).name));
                let Some(a) = self.human_answer(p, &title, Some(src.card), false, of, |g, acts| g.emptying(p, src, acts.to_vec()).unwrap_or(Action::Pass)) else { return };
                if a == Action::Pass { return }
                self.act(p, a);
                if self.over || !self.pl[p as usize].alive { return }
            }
            return;
        }
        if self.pl[p as usize].library.len() as i32 <= self.devotion(p, 1) || self.pl[p as usize].unread { return }
        let h = &self.pl[p as usize].hand;
        let acts: Vec<Action> = (0..h.len()).filter(|&k| empties(self.def(h[k]))).map(|k| Action::Cast(From::Hand(k), 0)).filter(|&a| self.legal(p, a)).collect();
        if let Some(a) = self.emptying(p, src, acts) {
            self.pl[p as usize].emptying = true;
            self.act(p, a);
            self.pl[p as usize].emptying = false;
        }
    }
    // (an Isochron Scepter with a counterspell on it is one)
    pub(super) fn engraved_counter(&self, m: &Perm) -> Option<&'static Fx> {
        let r = &self.def(m.hidden?).r;
        if r.exile_after.is_some() || r.delays > 0 || r.rebuffs || r.or_hand || r.quash { return None }
        r.spell.iter().find(|f| matches!(f, Fx::Counter { exile: false, .. }))
    }
    pub(super) fn casts_engraved(&self, a: Action) -> bool {
        if !self.any.zones { return false }
        let Action::Ability(id, k, _) = a else { return false };
        self.idx(id).is_some_and(|i| self.def(self.bf[i].card).r.act.get(k as usize).is_some_and(|x| matches!(x.fx.first(), Some(Fx::CastEngraved))))
    }
    pub(super) fn engraved_answer(&self, q: u8, m: &Perm, v: &View) -> Option<Action> {
        if !self.any.zones || m.hidden.is_none() { return None }
        let k = self.def(m.card).r.act.iter().position(|a| matches!(a.fx.first(), Some(Fx::CastEngraved)))?;
        let Fx::Counter { f, .. } = self.engraved_counter(m)? else { return None };
        let a = Action::Ability(m.id, k as u8, 0);
        (self.fits(f, v, q, m.id) && self.may_cast(q, m.hidden.unwrap(), Some(Place::Exile)) && self.legal(q, a)).then_some(a)
    }
    /// Something to cast again and again, or the piece of a combo.
    fn worth_engraving(&self, p: u8, c: CardId) -> bool {
        let d = self.def(c);
        d.types & INSTANT != 0 && d.mv <= 2 && (self.deck(p).pieces.get(c as usize).is_some_and(|x| *x) || d.r.spell.iter().any(|f| matches!(f, Fx::Counter { exile: false, .. })) && d.r.exile_after.is_none() && !d.r.quash || self.playable_free(p, c) && (d.draws || self.free_gain(p, c) > 0.1))
    }
    /// The first of these plays after which the library is no larger than the devotion.
    fn emptying(&self, p: u8, _src: &View, acts: Vec<Action>) -> Option<Action> {
        acts.into_iter().find(|&a| {
            if !matches!(a, Action::Cast(From::Hand(k), _) if self.pl[p as usize].hand.get(k).is_some_and(|&c| empties(self.def(c)))) { return false }
            let mut g = self.probe();
            g.pl[p as usize].emptying = true;
            g.act(p, a);
            g.pl[p as usize].library.len() as i32 <= g.devotion(p, 1)
        })
    }
    /// The best of these cards for the battlefield, one after the other.
    fn by_worth(&self, p: u8, mut v: Vec<CardId>) -> Vec<CardId> {
        v.sort();
        v.dedup();
        let mut v: Vec<(f32, CardId)> = v.into_iter().map(|c| (self.card_worth(c) + 3.0 * self.combo_gain(p, c), c)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().map(|x| x.1).collect()
    }

    // ---- effects
    pub(super) fn apply_zones(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let q = me as usize;
        let about = Some(c.src.card);
        let person = self.is_human(me);
        match fx {
            Fx::RaiseSome { f, n, exact, apart, tapped, sac } => {
                let f = &*f.at(c.x);
                let n = self.num(n, c).max(0) as usize;
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                let mut left: Vec<CardId> = self.pl[q].gy.iter().copied().filter(|&k| ok(self, k)).collect();
                let mut picked: Vec<CardId> = vec![];
                while picked.len() < n && !left.is_empty() && !self.over {
                    let order = self.by_worth(me, left.clone());
                    let title = if *exact { "Return which card to the battlefield?" } else { "Return which card to the battlefield? (Any number, one after the other.)" };
                    let Some(k) = self.choose_card(me, title, about, !*exact, &order, |_| Some(0)) else { break };
                    let card = order[k];
                    left.remove(left.iter().position(|&x| x == card).unwrap());
                    if *apart { left.retain(|&x| self.def(x).mv != self.def(card).mv) }
                    picked.push(card);
                }
                // (one of two targets may have gone meanwhile: the other one still returns)
                if picked.is_empty() { self.pl[q].no_target = true; return }
                if let Some(s) = sac {
                    let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.sacrificable(i) && g.fits_at(s, i, me, c.src.id)).collect::<Vec<_>>();
                    let least = |g: &Game| of(g).into_iter().min_by(|&a, &b| { let v = |i: usize| g.perm_value(i) - g.bf[i].until.is_some() as i32 as f32; v(a).total_cmp(&v(b)) });
                    let Some(i) = self.choose_perm(me, "Sacrifice which #?", about, false, of, least) else { say!(self, "    nothing to sacrifice"); return };
                    if !self.sacrificed(i) { return }
                }
                for card in picked {
                    let Some(k) = self.pl[q].gy.iter().position(|&x| x == card) else { continue };
                    self.pl[q].gy.remove(k);
                    say!(self, "    returns {}", self.def(card).name);
                    self.place = Some(Place::Graveyard);
                    self.enter(card, me, me, 0, *tapped, false, None);
                }
            }
            Fx::LivingDeath => {
                let mut back: Vec<(u8, CardId)> = vec![];
                for p in self.by_turn((0..self.pl.len() as u8).filter(|&p| self.pl[p as usize].alive).collect()) {
                    let (beasts, rest): (Vec<CardId>, Vec<CardId>) = std::mem::take(&mut self.pl[p as usize].gy).into_iter().partition(|&k| self.def(k).types & CREATURE != 0);
                    self.pl[p as usize].gy = rest;
                    if !beasts.is_empty() { self.hoarded(p) }
                    back.extend(beasts.into_iter().map(|k| (p, k)));
                }
                let all: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].types & CREATURE != 0 && self.sacrificable(i)).map(|i| self.bf[i].id).collect();
                if self.seated() { self.human_wipe(me, &all, Some(How::Sacrifice), &|g| g.go_together(&all, How::Sacrifice, true)) }
                say!(self, "    all creatures are sacrificed");
                self.go_together(&all, How::Sacrifice, true);
                for (p, k) in back {
                    say!(self, "    {} returns ({})", self.def(k).name, self.name(p));
                    self.place = Some(Place::Exile);
                    self.enter(k, p, p, 0, false, false, None);
                }
            }
            Fx::Haunt { f } => {
                let src = c.src.id;
                // (it left before that: nothing happens)
                let Some(i) = self.idx(src) else { return };
                self.bf[i].zoned.held = true;
                let mut all: Vec<(u8, CardId)> = (0..self.pl.len() as u8).filter(|&p| self.pl[p as usize].alive).flat_map(|p| self.pl[p as usize].gy.iter().map(move |&k| (p, k))).filter(|&(p, k)| self.fits(f, &View { ctrl: p, ..self.card_view(k, p) }, me, src)).collect();
                all.sort_by(|a, b| self.card_worth(b.1).total_cmp(&self.card_worth(a.1)).then(a.cmp(b)));
                all.dedup();
                if !person { all.truncate(6) }
                let go = |g: &mut Game, k: usize| {
                    let Some(&(p, card)) = all.get(k) else { return };
                    let gy = &mut g.pl[p as usize].gy;
                    gy.remove(gy.iter().position(|&x| x == card).unwrap());
                    say!(g, "    {} returns under the control of {}", g.def(card).name, g.name(me));
                    g.place = Some(Place::Graveyard);
                    let id = g.enter(card, p, me, 0, false, false, None);
                    if let (Some(i), Some(_)) = (g.idx(src), g.idx(id)) { g.bf[i].attached = id }
                    if p != me && g.any.aims { g.crime(me) }
                };
                let k = if all.len() < 2 { 0 } else { self.ask_by(me, "Return which creature?", about, all.len(), |g, k| Pick::Card(all[k].1).with(g.name(all[k].0)), |g| if g.depth > 0 { 0 } else { g.try_each(me, all.len(), go) }) };
                go(self, k);
                if let Some(i) = self.idx(src).filter(|&i| self.bf[i].attached == 0) { self.leave(i, How::Destroy); return }
                self.refresh();
            }
            Fx::Summon { f, gy } => {
                let f = &*f.at(c.x);
                let fits = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                // (somebody else would do the search: only the graveyard, `searches_now`)
                let library = !(self.any.seeks && *gy && self.agent_of(me).is_some());
                if library { self.before_search(me) }
                let here: Vec<CardId> = if *gy { self.pl[q].gy.iter().copied().filter(|&k| fits(self, k)).collect() } else { vec![] };
                let there: Vec<CardId> = if library { self.pl[q].library[self.search_from(me)..].iter().copied().filter(|&k| fits(self, k)).collect() } else { vec![] };
                let mut all: Vec<(CardId, bool)> = self.by_worth(me, here).into_iter().map(|k| (k, true)).collect();
                all.extend(self.by_worth(me, there).into_iter().filter(|k| person || !all.contains(&(*k, true))).map(|k| (k, false)).collect::<Vec<_>>());
                if !person {
                    let v = |k: CardId| self.card_worth(k) + 3.0 * self.combo_gain(me, k);
                    all.sort_by(|a, b| v(b.0).total_cmp(&v(a.0)));
                }
                let put = |g: &mut Game, (card, grave): (CardId, bool)| {
                    if grave { let z = &mut g.pl[q].gy; z.remove(z.iter().position(|&x| x == card).unwrap()); } else { g.take_out(me, card) }
                    if library { g.shuffle_library(me) }
                    say!(g, "    {} enters from the {}", g.def(card).name, if grave { "graveyard" } else { "library" });
                    g.place = Some(if grave { Place::Graveyard } else { Place::Library });
                    g.enter(card, me, me, 0, false, false, None);
                };
                let heads: Vec<Option<CardId>> = all.iter().map(|x| Some(x.0)).collect();
                let sure = self.winning_find(me, &heads, &|g, k| put(g, all[k]));
                if !person { if let Some(k) = sure { return put(self, all[k]) } all.truncate(7) }
                if all.is_empty() { if library { self.shuffle_library(me) } return }
                let k = self.ask_by(me, "Put which creature onto the battlefield?", about, all.len() + person as usize, |_, k| or_none(all.get(k).map(|x| Pick::Card(x.0).with(if x.1 { "from your graveyard" } else { "from your library" }))),
                    |g| if g.depth > 0 { 0 } else { g.try_each(me, all.len(), |g, k| put(g, all[k])) });
                match all.get(k) { Some(&x) => put(self, x), None => if library { self.shuffle_library(me) } }
            }
            Fx::CopySelf => if self.choose_may(me, "Copy it?", about, |_| true) { self.copy_spell(me, c.src.card, c.x) },
            Fx::BuryMany { f, n } => {
                self.before_search(me);
                for _ in 0..self.num(n, c) {
                    let from = self.search_from(me);
                    let all: Vec<CardId> = self.pl[q].library[from..].iter().copied().filter(|&k| self.fits(f, &self.card_view(k, me), me, 0)).collect();
                    let all = self.by_worth(me, all);
                    // one of each: what comes back by itself first
                    let best = |g: &Game| { let v = |k: CardId| (if g.def(k).gy { 6.0 } else { 0.0 }) + g.card_worth(k) - if g.pl[q].gy.contains(&k) { 20.0 } else { 0.0 }; (0..all.len()).max_by(|&a, &b| v(all[a]).total_cmp(&v(all[b])).then(b.cmp(&a))) };
                    let Some(k) = self.choose_card(me, "Put which card from your library into your graveyard?", about, true, &all, best) else { break };
                    say!(self, "    {} into the graveyard", self.def(all[k]).name);
                    self.take_out(me, all[k]);
                    self.to_gy(me, all[k]);
                }
                self.shuffle_library(me);
            }
            Fx::TopOff => {
                self.draw(me, 1);
                if self.over || !self.pl[q].alive { return }
                if let Some(i) = self.idx(c.src.id) { say!(self, "    {} on top of the library", self.def(c.src.card).name); self.leave(i, How::Top) }
            }
            Fx::TwoMore => {
                if !self.choose_may(me, "Draw two additional cards? (Then 4 life for each of two cards, or it goes back on top.)", about, |g| g.pl[q].library.len() > 5 && g.draws_safely(me, 2)) { return }
                self.draw(me, 2);
                if self.over || !self.pl[q].alive { return }
                let mut fresh = self.pl[q].fresh.clone();
                let mut held: Vec<CardId> = vec![];
                for &h in &self.pl[q].hand { if let Some(k) = fresh.iter().position(|&x| x == h) { fresh.remove(k); held.push(h) } }
                let back = |g: &mut Game, card: CardId| {
                    let k = g.pl[q].hand.iter().rposition(|&x| x == card).unwrap();
                    g.pl[q].hand.remove(k);
                    say!(g, "    puts a card back on top");
                    g.pl[q].library.push(card);
                    (g.pl[q].known_top, g.pl[q].topped) = (true, true);
                };
                let pay = |g: &mut Game| { say!(g, "    {} pays 4 life to keep a card", g.name(me)); g.lose_life(me, 4) };
                held.sort_by(|&a, &b| self.want(me, a).total_cmp(&self.want(me, b)).then(a.cmp(&b)));
                if person {
                    for _ in 0..2 {
                        let of = held.clone();
                        let Some(k) = self.choose_card(me, "Choose a card drawn this turn: 4 life for it, or it goes on top of your library", about, false, &of, |_| Some(0)) else { break };
                        held.remove(k);
                        let title = self.titled(me, || format!("Pay 4 life to keep {}?", self.def(of[k]).name));
                        let can = self.pl[q].life >= 4;
                        if can && self.choose_may(me, &title, Some(of[k]), |g| g.pl[q].life > 24 && g.want(me, of[k]) > 1.8) { pay(self) } else { back(self, of[k]) }
                    }
                    return;
                }
                held.truncate(2);
                // the worse one goes first, so that the better one is drawn next
                let life = self.pl[q].life;
                let n = held.len();
                let go = |g: &mut Game, keep: usize| { for &h in &held[..n - keep] { back(g, h) } for _ in 0..keep { pay(g) } };
                let ways = (0..=n).take_while(|&k| k == 0 || life > 4 * k as i32 + 5).count();
                let k = self.try_each(me, ways, go);
                go(self, k);
            }
            Fx::ExileTop => if let Some(k) = self.pop_top(me) { say!(self, "    exiles {}", self.def(k).name); self.pl[q].gone.push(k); self.hoarded(me) },
            Fx::Devout => {
                self.empty_first(me, &c.src);
                if self.over || !self.pl[q].alive { return }
                let n = self.devotion(me, 1);
                if n >= self.pl[q].library.len() as i32 {
                    say!(self, "    devotion {n}, {} cards in the library: {} wins", self.pl[q].library.len(), self.name(me));
                    return self.apply(&WIN, c);
                }
                let mut seen: Vec<CardId> = (0..n).filter_map(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                let best = |g: &Game| (0..seen.len()).max_by(|&a, &b| { let v = |k: usize| g.want(me, seen[k]) + g.combo_gain(me, seen[k]); v(a).total_cmp(&v(b)) });
                let top = self.choose_card(me, "Put which card on top of your library? (The rest goes to the bottom.)", about, true, &seen, best).map(|k| seen.remove(k));
                self.to_bottom(me, seen);
                if let Some(k) = top { self.pl[q].library.push(k); (self.pl[q].known_top, self.pl[q].topped) = (true, true) }
            }
            Fx::Lay => if let Some(k) = self.pop_top(me) { say!(self, "    lays a card aside"); self.pl[q].laid.push(k) },
            Fx::ExileTossed => if let Some(k) = self.pl[q].gy.iter().rposition(|&x| x == c.it.card) { self.pl[q].gy.remove(k); say!(self, "    {} is exiled", self.def(c.it.card).name); self.pl[q].gone.push(c.it.card); self.hoarded(me) },
            Fx::Refresh => {
                let hand = self.pl[q].hand.clone();
                let of: Vec<Pick> = hand.iter().map(|&k| Pick::Hand(k)).collect();
                // whatever is worth less than an unknown card
                let bad = |g: &Game| {
                    let mut v: Vec<(f32, usize)> = (0..hand.len()).map(|k| (g.want(me, hand[k]) + g.combo_keep(me, hand[k]), k)).filter(|x| x.0 < 1.5).collect();
                    v.sort_by(|a, b| a.0.total_cmp(&b.0));
                    v.truncate(g.pl[q].library.len().saturating_sub(3));
                    v.into_iter().map(|x| x.1).collect::<Vec<_>>()
                };
                let mut v = if person { self.choose_some(me, "Put which cards on the bottom of your library?", about, &of, 0, hand.len(), bad) } else { bad(self) };
                v.sort();
                let cards: Vec<CardId> = v.iter().rev().map(|&k| self.pl[q].hand.remove(k)).collect();
                let n = cards.len() as i32;
                say!(self, "    puts {n} cards on the bottom and draws {}", n + 1);
                self.to_bottom(me, cards);
                self.draw(me, n + 1);
            }
            Fx::Ripple { n, cost, life } => {
                let seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                if self.log.is_some() && !seen.is_empty() { say!(self, "    mills {}", seen.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", ")) }
                for &k in &seen { self.to_gy(me, k) }
                let mut all: Vec<CardId> = seen.into_iter().filter(|k| self.pl[q].gy.contains(k)).collect();
                all.sort_by(|&a, &b| self.want(me, b).total_cmp(&self.want(me, a)));
                all.dedup();
                if all.is_empty() || !self.can_pay(me, cost, None, 0) || self.pl[q].life < *life || !person && self.pl[q].life <= *life + 5 { return }
                let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) {
                    g.pay(me, cost, None, 0);
                    g.lose_life(me, *life);
                    let z = &mut g.pl[q].gy;
                    if let Some(i) = z.iter().rposition(|&x| x == card) { z.remove(i); say!(g, "    pays {} and {life} life for {}", cost_text(cost), g.def(card).name); g.pl[q].hand.push(card) }
                };
                let title = self.titled(me, || format!("Pay {} and {life} life for which card?", cost_text(cost)));
                let k = self.ask_each(me, &title, about, all.len() + 1, |_, k| or_none(all.get(k).map(|&x| Pick::Card(x))), go);
                go(self, k);
            }
            Fx::Seal => { say!(self, "    {} can't cast any more spells this turn", self.name(me)); self.pl[q].sealed = true }
            Fx::LookOver { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                // (what can be played from there first)
                let v = |g: &Game, k: CardId| g.want(me, k) + g.combo_gain(me, k) + if g.sees_top(me) && if g.def(k).types & LAND != 0 { g.pl[q].land_drops > 0 && g.land_way(me, k, From::Top).is_some() } else { !g.roads(me, k, From::Top, None).is_empty() && g.def(k).mv <= g.mana_available(me) } { 4.0 } else { 0.0 };
                seen.sort_by(|&a, &b| v(self, b).total_cmp(&v(self, a)));
                self.order_top(me, about, &mut seen);
                let some = !seen.is_empty();
                self.pl[q].library.extend(seen.into_iter().rev());
                self.pl[q].known_top |= some;
                self.pl[q].topped |= some;
                if let Some(i) = self.idx(c.src.id) { self.bf[i].zoned.looked = true }
            }
            Fx::OpenGrave { f } => {
                let gy = self.pl[q].gy.clone();
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                let best = |g: &Game| (0..gy.len()).filter(|&k| ok(g, gy[k])).map(|k| {
                    let mut h = g.probe();
                    h.pl[q].opened.push(gy[k]);
                    let can = [0, 1].iter().any(|&x| h.legal(me, Action::Cast(From::Gy(k), x)));
                    ((can as i32 as f32) * (3.0 + g.card_worth(gy[k])), k)
                }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
                let Some(k) = self.choose_seen(me, "You may cast which card from your graveyard this turn?", about, false, &gy, ok, best) else { self.pl[q].no_target = true; return };
                say!(self, "    {} may be cast from the graveyard", self.def(gy[k]).name);
                self.pl[q].opened.push(gy[k]);
            }
            Fx::Boundless => self.pl[q].boundless = true,
            Fx::Piles { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                if self.log.is_some() { say!(self, "    reveals {}", seen.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", ")) }
                let o = self.opps(me);
                let Some(by) = self.choose_player(me, "Which opponent makes the piles?", about, &o, |g| g.players(&Sel::WeakOpp, &g.ctx(me, g.card_view(c.src.card, me))).first().copied()).or(o.first().copied()) else { return };
                let v = |g: &Game, k: CardId| g.want(me, k) + g.combo_gain(me, k) + if g.def(k).types & LAND == 0 { 0.1 * g.def(k).mv as f32 } else { 0.0 };
                seen.sort_by(|&a, &b| v(self, b).total_cmp(&v(self, a)));
                // as even as it gets
                let even = |g: &Game| {
                    let w: Vec<f32> = seen.iter().map(|&k| v(g, k)).collect();
                    let all: f32 = w.iter().sum();
                    let m = (0..1u32 << w.len()).min_by(|&a, &b| { let d = |m: u32| ((0..w.len()).filter(|k| m >> k & 1 == 1).map(|k| w[k]).sum::<f32>() - all / 2.0).abs(); d(a).total_cmp(&d(b)) }).unwrap();
                    (0..w.len()).filter(|k| m >> k & 1 == 1).collect::<Vec<_>>()
                };
                let of: Vec<Pick> = seen.iter().map(|&k| Pick::Card(k)).collect();
                let title = self.titled(by, || format!("{} gets one of two piles: which cards are in the first one?", self.name(me)));
                let one = if self.is_human(by) { self.choose_some(by, &title, about, &of, 0, seen.len(), even) } else { even(self) };
                let piles: [Vec<CardId>; 2] = [true, false].map(|a| (0..seen.len()).filter(|k| one.contains(k) == a).map(|k| seen[k]).collect());
                let words = |g: &Game, p: &Vec<CardId>| if p.is_empty() { "nothing".to_string() } else { p.iter().map(|&k| g.def(k).name.as_str()).collect::<Vec<_>>().join(", ") };
                let k = self.ask_by(me, "Which pile goes to your hand?", about, 2, |g, k| Pick::Text(words(g, &piles[k])), |g| { let s = |p: &Vec<CardId>| p.iter().map(|&k| v(g, k)).sum::<f32>(); (s(&piles[1]) > s(&piles[0])) as usize });
                say!(self, "    to hand: {}", words(self, &piles[k]));
                self.pl[q].hand.extend(&piles[k]);
                for &x in &piles[1 - k] { self.to_gy(me, x) }
            }
            Fx::Harness => if let Some(i) = self.idx(c.src.id) { say!(self, "    {} is harnessed", self.def(c.src.card).name); self.bf[i].charge = 1 },
            Fx::Engrave { f } => {
                if self.idx(c.src.id).is_none() { return }
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                let best = |g: &Game| (0..g.pl[q].hand.len()).filter(|&k| ok(g, g.pl[q].hand[k]) && g.worth_engraving(me, g.pl[q].hand[k])).max_by(|&a, &b| { let v = |k: usize| { let c = g.pl[q].hand[k]; g.def(c).r.value.unwrap_or(1.0 + g.def(c).mv as f32) + if g.deck(me).pieces.get(c as usize).is_some_and(|x| *x) { 20.0 } else { 0.0 } }; v(a).total_cmp(&v(b)) });
                let Some(k) = self.choose_hand(me, "Exile which card from your hand with it?", about, true, ok, best) else { return };
                let card = self.pl[q].hand.remove(k);
                say!(self, "    {} is exiled with it", self.def(card).name);
                if let Some(i) = self.idx(c.src.id) { (self.bf[i].hidden, self.bf[i].hid_of) = (Some(card), me) }
            }
            Fx::CastEngraved => {
                let Some(card) = self.idx(c.src.id).and_then(|i| self.bf[i].hidden) else { return };
                // in answer to a spell
                if self.engraved_counter(&self.bf[self.idx(c.src.id).unwrap()]).is_some() {
                    if self.stack.last().is_some_and(|s| s.ctrl != me) { self.cast_free(me, card, me, After::Nowhere, false, false) }
                    return;
                }
                if !self.castable_free(me, card) || person && !self.may_free(me, card) { return }
                self.cast_free(me, card, me, After::Nowhere, false, false);
            }
            Fx::CastAllTops => {
                let mut found = vec![];
                for p in self.by_turn((0..self.pl.len() as u8).filter(|&p| self.pl[p as usize].alive).collect()) { if let Some(k) = self.exile_to_spell(p) { found.push((k, p)) } }
                while !self.over && self.pl[q].alive && self.cast_one(me, &mut found, 99, After::Graveyard) { self.settle() }
                for (k, p) in found { self.pl[p as usize].gone.push(k) }
            }
            Fx::CastCopies { f } => {
                let gy = &self.pl[q].gy;
                let mut of: Vec<CardId> = gy.iter().copied().filter(|&k| self.fits(f, &self.card_view(k, me), me, 0)).collect();
                if c.x != 1 {
                    of.sort_by_key(|&k| (-self.def(k).mv, k));
                    of.dedup();
                    if !person { of.retain(|&k| self.playable_free(me, k)); of.truncate(7) }
                    let go = |g: &mut Game, k: usize| if let Some(&card) = of.get(k) {
                        let z = &mut g.pl[q].gy;
                        z.remove(z.iter().position(|&x| x == card).unwrap());
                        g.pl[q].gone.push(card);
                        say!(g, "    exiles {}", g.def(card).name);
                        g.cast_one(me, &mut vec![(card, me)], 99, After::Nowhere);
                    };
                    if of.is_empty() { self.pl[q].no_target = true; return }
                    let k = self.ask_each(me, "Copy which card of your graveyard?", about, of.len(), |_, k| Pick::Card(of[k]), go);
                    return go(self, k);
                }
                say!(self, "    exiles {}", of.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", "));
                self.pl[q].gy.retain(|k| !of.contains(k));
                self.pl[q].gone.extend(&of);
                let mut cards: Vec<(CardId, u8)> = of.into_iter().map(|k| (k, me)).collect();
                while !self.over && self.pl[q].alive && self.cast_one(me, &mut cards, 99, After::Nowhere) { self.settle() }
            }
            Fx::SeekCast { mv } => {
                self.before_search(me);
                let mut all: Vec<CardId> = self.pl[q].library[self.search_from(me)..].to_vec();
                all.sort();
                all.dedup();
                let free = |g: &Game, k: CardId| c.x == 1 && g.def(k).mv <= *mv && g.def(k).types & LAND == 0;
                let put = |g: &mut Game, card: CardId| {
                    g.take_out(me, card);
                    g.shuffle_library(me);
                    if free(g, card) && g.castable_free(me, card) && (!g.is_human(me) || g.may_free(me, card)) { return g.cast_free(me, card, me, After::Graveyard, false, false) }
                    say!(g, "    a card to hand");
                    g.pl[q].hand.push(card);
                };
                let heads: Vec<Option<CardId>> = all.iter().map(|&k| Some(k)).collect();
                if let Some(k) = self.winning_find(me, &heads, &|g, k| put(g, all[k])) { return put(self, all[k]) }
                if !person {
                    // the best few for the hand, and the best few to cast at once
                    let v = |k: CardId| self.wished(me, k) + self.want(me, k) + self.combo_gain(me, k);
                    all.sort_by(|&a, &b| v(b).total_cmp(&v(a)).then(a.cmp(&b)));
                    let mut now: Vec<CardId> = all.iter().copied().filter(|&k| free(self, k)).collect();
                    now.sort_by(|&a, &b| { let v = |k: CardId| self.card_worth(k) + self.def(k).mv as f32; v(b).total_cmp(&v(a)).then(a.cmp(&b)) });
                    all.truncate(5);
                    all.extend(now.into_iter().take(6));
                } else { let g = &*self; all.sort_by_key(|&k| (&g.def(k).name, k)) }
                if all.is_empty() { return }
                let k = self.ask_by(me, "Search your library for which card?", about, all.len(), |g, k| if free(g, all[k]) { Pick::Card(all[k]).with("may be cast at once") } else { Pick::Card(all[k]) }, |g| if g.depth > 0 { 0 } else { g.try_each(me, all.len().min(12), |g, k| put(g, all[k])) });
                put(self, all[k]);
            }
            Fx::TaintedPact => {
                let mut names: Vec<&str> = vec![];
                let all = self.pl[q].emptying || self.has(me, |r| r.wins_empty) && self.own_turn_next(me);
                while let Some(k) = self.pop_top(me) {
                    let name = self.def(k).name.as_str();
                    let twice = names.contains(&name);
                    names.push(name);
                    say!(self, "    exiles {name}");
                    if twice { self.pl[q].gone.push(k); break }
                    let n = names.len();
                    let good = |g: &Game| !all && (g.combo_gain(me, k) > 1.0 || if g.def(k).types & LAND != 0 { g.lands(me) < 4 } else { g.want(me, k) >= 2.4 - 0.15 * n as f32 && g.def(k).mv <= g.lands(me) + 3 } || g.pl[q].library.len() < 30);
                    let title = self.titled(me, || format!("Put {name} into your hand? (Else the next card is exiled.)"));
                    if self.choose_may(me, &title, Some(k), good) { say!(self, "    {name} to hand"); self.pl[q].hand.push(k); break }
                    self.pl[q].gone.push(k);
                    if self.over { return }
                }
                self.hoarded(me);
            }
            Fx::Consult => {
                let mut all = self.pl[q].library.clone();
                { let g = &*self; all.sort_by_key(|&k| (&g.def(k).name, k)) }
                all.dedup();
                let none = self.pl[q].emptying || self.has(me, |r| r.wins_empty);
                let k = self.ask_by(me, "Name a card", about, all.len() + 1, |_, k| all.get(k).map_or(Pick::Text("A card that isn't in your library".into()), |&x| Pick::Card(x)), |g| if none { all.len() } else { g.pick_card(me, &all).map_or(all.len(), |x| x.0) });
                let name = all.get(k).map(|&k| self.def(k).name.as_str());
                say!(self, "    names {}", name.unwrap_or("a card that isn't there"));
                for _ in 0..6 { if let Some(k) = self.pop_top(me) { self.pl[q].gone.push(k) } }
                let mut n = 0;
                while let Some(k) = self.pop_top(me) {
                    if Some(self.def(k).name.as_str()) == name { say!(self, "    {} to hand", self.def(k).name); self.pl[q].hand.push(k); break }
                    self.pl[q].gone.push(k);
                    n += 1;
                }
                say!(self, "    {} cards are exiled, {} are left", n + 6, self.pl[q].library.len());
                self.hoarded(me);
            }
            Fx::Approach => {
                if c.src.from_hand && self.pl[q].approaches >= 2 { say!(self, "    {} has cast {} before and wins", self.name(me), self.def(c.src.card).name); return self.apply(&WIN, c) }
                self.gain(me, 7);
            }
            Fx::Unload { f } => {
                let hand = self.pl[q].hand.clone();
                let of: Vec<usize> = (0..hand.len()).filter(|&k| self.fits(f, &self.card_view(hand[k], me), me, 0)).collect();
                let show: Vec<Pick> = of.iter().map(|&k| Pick::Hand(hand[k])).collect();
                let v = if person { self.choose_some(me, "Put which cards onto the battlefield?", about, &show, 0, of.len(), |_| (0..of.len()).collect()) } else { (0..of.len()).collect() };
                for card in v.into_iter().map(|k| hand[of[k]]) {
                    let Some(k) = self.pl[q].hand.iter().position(|&x| x == card) else { continue };
                    self.pl[q].hand.remove(k);
                    say!(self, "    puts {} onto the battlefield", self.def(card).name);
                    self.enter(card, me, me, 0, false, false, None);
                }
            }
            Fx::ExperiencedReturn => {
                let n = self.pl[q].experience;
                let all: Vec<CardId> = self.pl[q].gy.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0).collect();
                let mut all = self.by_worth(me, all);
                if all.is_empty() { return }
                if !person { let (a, b): (Vec<CardId>, Vec<CardId>) = all.into_iter().partition(|&k| self.def(k).mv <= n); all = a.into_iter().take(5).chain(b.into_iter().take(3)).collect() }
                let go = |g: &mut Game, k: usize| {
                    let card = all[k];
                    let z = &mut g.pl[q].gy;
                    z.remove(z.iter().position(|&x| x == card).unwrap());
                    let there = g.def(card).mv <= n;
                    say!(g, "    returns {} {}", g.def(card).name, if there { "to the battlefield" } else { "to hand" });
                    if there { g.place = Some(Place::Graveyard); g.enter(card, me, me, 0, false, false, None); } else { g.pl[q].hand.push(card) }
                };
                let k = self.ask_each(me, "Return which creature card?", about, all.len(), |g, k| Pick::Card(all[k]).with(if g.def(all[k]).mv <= n { "to the battlefield" } else { "to your hand" }), go);
                go(self, k);
            }
            Fx::Venom => self.poison(c.that, c.n),
            Fx::OnceMay { fx } => {
                if self.idx(c.src.id).is_some_and(|i| self.bf[i].ticks > 0) { return }
                let title = self.titled(me, || format!("{}? (Only once each turn.)", self.words(fx)));
                if !self.choose_may(me, &title, about, |g| g.pl[q].library.len() > 10) { return }
                if let Some(i) = self.idx(c.src.id) { self.bf[i].ticks = 1 }
                self.run(fx, c);
            }
            Fx::RevealFor { f } => { let of: Vec<u8> = f.0.iter().map(|f| f.types).collect(); self.reveal_until(me, 1, true, |d| of.iter().any(|&t| d.types & t == t)) }
            Fx::Unify => {
                let mut rest = vec![];
                let mut found = None;
                while let Some(k) = self.pop_top(me) {
                    let d = self.def(k);
                    if d.legendary && d.types & LAND == 0 && d.mv < c.it.mv { found = Some(k); break }
                    rest.push(k);
                }
                let Some(card) = found else { return self.to_bottom(me, rest) };
                say!(self, "    exiles {} after {} others", self.def(card).name, rest.len());
                let cast = self.takes_free(me, card);
                self.to_bottom(me, rest);
                if !(cast && self.cast_inside(me, card, Place::Exile)) { self.to_bottom(me, vec![card]) }
            }
            Fx::Ransack { n } => {
                let (n, o) = (self.num(n, c), c.that);
                let mut cards: Vec<(CardId, u8)> = (0..n).filter_map(|_| self.pop_top(o)).map(|k| (k, o)).collect();
                if cards.is_empty() { return }
                say!(self, "    exiles {} of {}", cards.iter().map(|k| self.def(k.0).name.as_str()).collect::<Vec<_>>().join(", "), self.name(o));
                self.hoarded(o);
                while !self.over && self.pl[q].alive && self.cast_one(me, &mut cards, n, After::Graveyard) { self.settle() }
                for (k, o) in cards { self.pl[o as usize].gone.push(k) }
            }
            Fx::Flock { n } => {
                let n = self.num(n, c);
                let mut seen: Vec<CardId> = (0..n).filter_map(|_| self.pop_top(me)).collect();
                // (lands go onto the battlefield anyway)
                let best = |g: &Game| (0..seen.len()).filter(|&k| g.def(seen[k]).types & LAND == 0).max_by(|&a, &b| g.want(me, seen[a]).total_cmp(&g.want(me, seen[b])));
                if let Some(k) = self.choose_card(me, "Put which of these cards into your hand?", about, true, &seen, best) { let card = seen.remove(k); say!(self, "    takes {}", self.def(card).name); self.pl[q].hand.push(card) }
                let of: Vec<usize> = (0..seen.len()).filter(|&k| self.def(seen[k]).types & LAND != 0).collect();
                let show: Vec<Pick> = of.iter().map(|&k| Pick::Card(seen[k])).collect();
                let v: Vec<usize> = if person { self.choose_some(me, "Put which lands onto the battlefield tapped?", about, &show, 0, of.len(), |_| (0..of.len()).collect()) } else { (0..of.len()).collect() };
                let lands: Vec<usize> = v.into_iter().map(|k| of[k]).collect();
                for (k, card) in seen.into_iter().enumerate() {
                    if !lands.contains(&k) { self.to_gy(me, card); continue }
                    say!(self, "    puts {} onto the battlefield tapped", self.def(card).name);
                    self.place = Some(Place::Library);
                    self.enter(card, me, me, 0, true, false, None);
                }
            }
            Fx::MaySac { f, then } => {
                let src = c.src;
                let mut of: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.sacrificable(i) && self.fits_at(f, i, me, src.id)).map(|i| (self.perm_value(i), self.bf[i].id)).collect();
                of.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                if !person { let mut seen = vec![]; of.retain(|x| { let m = &self.bf[self.idx(x.1).unwrap()]; let k = (m.card, m.p); !seen.contains(&k) && { seen.push(k); true } }); of.truncate(8) }
                if of.is_empty() { return }
                let go = |g: &mut Game, k: usize| {
                    let Some(i) = of.get(k).and_then(|x| g.idx(x.1)) else { return };
                    let v = g.view(i);
                    if !g.sacrificed(i) { return }
                    let mut c = Ctx { it: v, ..g.ctx(me, src) };
                    g.run(then, &mut c);
                };
                let k = self.ask_each(me, "Sacrifice which #?", about, of.len() + 1, |_, k| or_none(of.get(k).map(|x| Pick::Perm(x.1))), go);
                go(self, k);
            }
            _ => unreachable!(),
        }
    }
}
/// It can empty its player's library.
fn empties(d: &Card) -> bool { d.r.spell.iter().any(|f| matches!(f, Fx::Consult | Fx::TaintedPact)) }
/// It wins with an empty library.
fn wins_on_empty(d: &Card) -> bool { d.r.wins_empty || d.r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Devout))) }

#[cfg(test)]
impl Game {
    pub fn counterspell_for(&self, q: u8, p: u8, v: &View) -> bool { self.counterspell(q, p, v).is_some() }
    pub fn pay_now(&mut self, p: u8, cost: &Cost) { self.pay(p, cost, None, 0); self.settle() }
    pub fn untap(&mut self, id: u32) { if let Some(i) = self.idx(id) { self.bf[i].tapped = false } }
    pub fn small_cost(&self, c: CardId) -> bool { self.costs_little(c) }
}
