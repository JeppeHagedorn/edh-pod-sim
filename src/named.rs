//! Rules of cards that are mapped by name, in the order of how much they are played (what `any.named` looks for): what entered or died together, whatever
//! becomes untapped, creatures that have to attack somebody else, borrowed activated abilities, mana of any colour, what a counterspell sets off, and effects
//! of a card or two. The entries are in data/cards/common.json. A child module of game.rs.
use super::*;
use crate::human::{or_none, yes_no, Pick};
use crate::say;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct State {
    /// what has entered, died or gone from a library into a graveyard this turn, and when (`wave`: what happens at once has the same number)
    pub(super) log: Vec<(Ev, View, u32)>,
    pub(super) wave: u32,
    /// whose opponents' creatures have to attack somebody else, until that player's next turn (Kardur)
    furies: Vec<u8>,
    /// who loses at the end of an extra turn, and whether it has begun
    last: Vec<(u8, bool)>,
    /// the mana spent on the last spell that was cast
    pub(super) spent: i32,
    /// this proliferating is one of several
    pub(super) again: bool,
    /// (worked out by `refresh`) who may spend mana as though it were of any colour: 1 for everything, 2 for abilities of their creatures
    dyes: [u8; 8],
    // --- the second half
    /// the creatures that were tapped to convoke the last spell, and which spell that was
    pub(super) convoked: (CardId, Vec<u32>),
    /// how often each player has activated an equip ability this turn / each player's speed, and who has already got faster this turn
    pub(super) equips: [u8; 8],
    speed: [u8; 8],
    revved: u8,
    /// whose opponents can cast spells only from hand, until that player's next turn / nobody can attack this turn
    pub(super) barred: Vec<u8>,
    pub(super) becalmed: bool,
    /// permanents that go back at the end of this player's next turn, and the turn in which they were taken
    nabbed: Vec<(u32, u8, u32)>,
    /// tokens, and the card in exile that goes to its owner's hand when they leave
    guarded: Vec<(u32, CardId, u8)>,
    /// the Phyrexian mana of the last spell was paid with life / one effect makes several copies / who draws for creatures that died after a blitz
    pub(super) bled: bool,
    pub(super) several: bool,
    draws: Vec<u8>,
    blitzed: Vec<u32>,
    /// the spell that was just taken off the stack belongs to who took it / (a trial) what an ability has aimed at
    pub(super) seized: bool,
    pub(super) aims: Option<Vec<u32>>,
    // --- names2
    /// keywords and more for a while
    pub(super) lent: Vec<names2::Lent>,
    /// (worked out by `refresh`) everything is colorless
    pub(super) drab: bool,
    /// what has attacked whom this turn (`once_each`) / who has had a free spell from what this turn / the copies promised for the next instant or sorcery
    pub(super) fought: Vec<(u32, u8)>,
    pub(super) offered: Vec<u32>,
    pub(super) echoes: Vec<(u8, i32)>,
    pub(super) mucks: i32,
    /// what the creatures of each player have been dealt beyond lethal damage since the last `Track` of that
    pub(super) over: [i32; 8],
    /// who casts from the graveyard this turn, while what would go there is exiled (Forgotten Cellar)
    pub(super) cellar: Vec<u8>,
    /// the combat damage that is being dealt to players: by whom, to whom, how much
    pub(super) volley: Vec<(View, u8, i32)>,
    /// lent triggers that happen only once each turn: whose, which
    pub(super) lent_once: Vec<(u32, CardId, u8)>,
    /// the source of the trigger that may be copied now
    pub(super) about: Option<View>,
    /// nobody loses life this turn
    pub(super) no_loss: bool,
    /// what an Equipment that `binds` is attached to / commanders that go home at the next end step
    pub(super) bound: Vec<(u32, u32, u8, CardId)>,
    pub(super) called: Vec<u32>,
    // --- names3
    pub(super) more: names3::More,
    // --- named3
    pub(crate) third: named3::Third,
    // --- names4
    pub(super) four: names4::Four,
    // --- named6
    pub(super) six: named6::Six,
}
/// (`Playable::by`) an airbent card: castable for {2}
pub(super) const AIRBENT: u32 = 1 << 26;
/// (`Playable::by`) a card that was searched for: like one in hand
pub const STASHED: u32 = 1 << 24;
/// (`Playable::by`) exiled with this permanent: playable for life in its controller's turn, as long as it is there
const HOARD: u32 = 1 << 25;
pub(super) fn hoarded_by(by: u32) -> Option<u32> { (by & !(HOARD - 1) == HOARD).then_some(by & (HOARD - 1)) }
impl State {
    // --- names2
    pub(super) fn lattice_dyes(&mut self) { for d in &mut self.dyes { *d |= 1 } }
    pub(super) fn last_begins(&mut self, p: u8) { if let Some(x) = self.last.iter_mut().rev().find(|x| x.0 == p && !x.1) { x.1 = true } }
    pub(super) fn last_skipped(&mut self, p: u8) { if let Some(k) = self.last.iter().rposition(|x| x.0 == p && !x.1) { self.last.remove(k); } }
}
static LOSE: Fx = Fx::LoseGame;
static COPY: Fx = Fx::CopyCast;
static ANYTHING: std::sync::OnceLock<Filter> = std::sync::OnceLock::new();

impl Game {
    // ---- what is looked for
    /// For the pilot: what these rules are worth to p (ice that is gone from Dark Depths).
    pub(crate) fn named_value(&self, p: u8) -> f32 {
        let more = self.echo_value(p) + self.veil_value(p) + self.meant_value(p);
        more + self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| { let r = &self.def(m.card).r; if r.thaw == 0.0 { 0.0 } else { let n = match &r.charges { Some(Num::Lit(n)) => *n, _ => 0 }; r.thaw * (n - m.charge).clamp(0, n) as f32 } }).sum::<f32>()
    }
    /// The condition of a rule of this permanent holds, or it has none.
    pub(super) fn holds_for(&self, m: &Perm, k: &Option<Cond>) -> bool {
        k.as_ref().is_none_or(|k| self.idx(m.id).is_some_and(|i| self.cond(k, &self.ctx(m.ctrl, self.view(i)))))
    }
    /// A turn of p's begins.
    pub(super) fn named_turn(&mut self, p: u8) {
        self.names2_turn(p);
        self.names3_turn();
        self.named3_turn();
        // --- names4
        self.names4_turn(p);
        self.named6_turn();
        self.named.log.clear();
        self.named.furies.retain(|&q| q != p);
        for m in &mut self.bf { if m.quiet { (m.quiet, m.stilled) = (false, false) } (m.past, m.brisk, m.foiled) = (0, false, false) }
        (self.named.equips, self.named.revved, self.named.becalmed) = ([0; 8], 0, false);
        self.named.barred.retain(|&q| q != p);
    }
    /// A turn of p's ends: what was taken until the end of it goes back.
    pub(super) fn named_ends(&mut self, p: u8) {
        self.names2_ends(p);
        self.named3_ends(p);
        // --- names4
        self.names4_ends(p);
        let turn = self.turn;
        let (over, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.named.nabbed).into_iter().partition(|x| x.1 == p && x.2 < turn);
        self.named.nabbed = rest;
        for (id, q, _) in over { self.claim_ends(id, q) }
    }
    /// q has lost life: whoever's turn it is may get faster (702.179).
    pub(super) fn rev_up(&mut self, q: u8) {
        let p = self.active;
        let s = self.named.speed[p as usize & 7];
        if q == p || !(1..4).contains(&s) || self.named.revved >> p & 1 == 1 { return }
        self.named.revved |= 1 << p;
        self.named.speed[p as usize & 7] = s + 1;
        say!(self, "    the speed of {} is {}", self.name(p), s + 1);
    }
    /// For each creature type among these cards, by name, which of them have it.
    fn card_kinds(&self, of: &[CardId]) -> Vec<(String, u128)> {
        let mut all: Vec<(String, u128)> = vec![];
        let kinds = |k: CardId| { let d = self.def(k); let mut v = self.db.sub_names(d.subs & !self.db.other_types); v.extend(d.kinds.iter().cloned()); v.sort(); v.dedup(); v };
        for (i, &k) in of.iter().enumerate().take(128) {
            if self.def(k).kw & CHANGELING != 0 { continue }
            for n in kinds(k) { match all.iter_mut().find(|x| x.0 == n) { Some(x) => x.1 |= 1 << i, None => all.push((n, 1 << i)) } }
        }
        let every = of.iter().enumerate().take(128).filter(|(_, &k)| self.def(k).kw & CHANGELING != 0).fold(0u128, |a, (i, _)| a | 1 << i);
        if every != 0 { for x in &mut all { x.1 |= every } if all.is_empty() { all.push(("Shapeshifter".into(), every)) } }
        all.sort();
        all
    }
    /// The creatures of the active player attack whoever else has made them (508.1d: goaded is what comes nearest, and has the same rules).
    pub(super) fn rampage(&mut self) {
        let p = self.active;
        for q in self.named.furies.clone().into_iter().filter(|&q| q != p && self.pl[q as usize].alive) {
            for m in self.bf.iter_mut().filter(|m| m.ctrl == p && m.types & CREATURE != 0) { m.goaded |= 1 << q }
        }
    }
    /// The last part of `refresh` for these rules.
    pub(super) fn refresh_named(&mut self) {
        if !self.any.ivy { for m in &mut self.bf { m.stilled = m.quiet } }
        self.named.dyes = [0; 8];
        for m in &mut self.bf { m.gilded |= m.shapes.iter().any(|s| s.gild); if self.named.becalmed && m.types & CREATURE != 0 { m.kw |= CANT_ATTACK } }
        for m in &mut self.bf { m.motley = 0 }
        // (a pair lasts as long as both are creatures of the same player, and one of them says so)
        for i in 0..self.bf.len() {
            if self.bf[i].mate == 0 { continue }
            let ok = self.bf[i].types & CREATURE != 0 && self.idx(self.bf[i].mate).is_some_and(|j| self.bf[j].mate == self.bf[i].id && self.bf[j].ctrl == self.bf[i].ctrl && self.bf[j].types & CREATURE != 0);
            if !ok { let (id, mate) = (self.bf[i].id, self.bf[i].mate); self.bf[i].mate = 0; if let Some(j) = self.idx(mate) { if self.bf[j].mate == id { self.bf[j].mate = 0 } } }
        }
        for i in 0..self.bf.len() {
            if !self.bf[i].acres { continue }
            let n = self.bf.iter().filter(|m| m.ctrl == self.bf[i].ctrl && m.types & LAND != 0).count() as i32;
            self.bf[i].p += n;
            self.bf[i].t += n;
        }
        for k in 0..self.bf.len() {
            if self.bf[k].blank { continue }
            let (r, p, id) = (&self.def(self.bf[k].card).r, self.bf[k].ctrl, self.bf[k].id);
            if r.engines && self.named.speed[p as usize & 7] == 0 { self.named.speed[p as usize & 7] = 1 }
            // (they count from the moment on in which the condition holds)
            if let Some((n, c)) = &r.tills {
                if p == self.active && !self.bf[k].tilled && self.cond(c, &self.ctx(p, self.view(k))) { self.bf[k].tilled = true; self.pl[p as usize].land_drops += n }
            }
            if !r.dyes.is_empty() { self.named.dyes[p as usize & 7] |= if r.dyes == "all" { 1 } else { 2 } }
            if r.guildpact {
                let all = self.db.soil_types();
                for m in self.bf.iter_mut().filter(|m| m.ctrl == p) { if m.types & LAND != 0 { m.subs |= all } else { m.motley = 31 } }
            }
            if !r.tints.is_empty() { if let Some(j) = self.idx(self.bf[k].attached) { self.bf[j].motley = mask_of(&r.tints) & 31 } }
            if let Some((f, c)) = &r.prot_all {
                let c = COLORS.iter().enumerate().filter(|(_, x)| c.contains(**x)).fold(0, |a, (i, _)| a | 1u8 << i);
                for i in 0..self.bf.len() { if self.fits_at(f, i, p, id) { self.bf[i].aprot |= c } }
            }
            if let Some(f) = &r.twins_bonus {
                for i in 0..self.bf.len() {
                    if self.bf[i].types & CREATURE == 0 || !self.fits_at(f, i, p, id) { continue }
                    let n = (0..self.bf.len()).filter(|&j| j != i && self.bf[j].ctrl == self.bf[i].ctrl && self.bf[j].types & CREATURE != 0 && (self.bf[j].card == self.bf[i].card || self.any.ivy && self.same_name(self.bf[j].card, self.bf[i].card))).count() as i32;
                    self.bf[i].p += n;
                    self.bf[i].t += n;
                }
            }
        }
        // --- names2
        self.refresh_names2();
        self.refresh_names3();
        // --- names4
        self.refresh_names4();
        // --- named6
        self.bridged();
    }
    /// What this costs somebody who may spend mana as though it were mana of any colour ({C} stays what it is).
    pub(super) fn dyed(&self, p: u8, cost: &Cost, spell: Option<&View>) -> Option<Cost> {
        if !self.any.named { return None }
        let k = self.named.dyes[p as usize & 7];
        // --- named6
        let k = if k & 1 == 0 && spell.is_some_and(|v| self.dyed_for(p, v)) { 1 } else { k };
        if k == 0 || k & 1 == 0 && !spell.is_some_and(|v| v.id != 0 && v.ctrl == p && v.types & CREATURE != 0) { return None }
        let n: u8 = cost.c.iter().sum();
        if n == 0 && (cost.h.1 == 0 || cost.h.0 == 32) { return None }
        Some(Cost { c: [0; 5], g: cost.g.saturating_add(n), h: if cost.h.0 == 32 { cost.h } else { (cost.h.0 | 63, cost.h.1) }, ..*cost })
    }
    /// How much less p's spell costs by `Rules::less_also`.
    pub(super) fn less_also(&self, p: u8, v: &View) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).flat_map(|m| self.def(m.card).r.less_also.iter().map(move |l| (m, l))).filter(|(m, l)| self.fits(&l.f, v, p, m.id)).map(|(_, l)| self.num(&l.n, &self.ctx(p, *v))).sum()
    }
    pub(super) fn hand_less(&self, p: u8) -> usize {
        if !self.any.named { return 0 }
        self.bf.iter().filter(|m| m.ctrl != p && !m.blank).map(|m| self.def(m.card).r.hand_less.max(0) as usize).sum()
    }
    pub(super) fn mills_more(&self, p: u8) -> i32 { self.bf.iter().filter(|m| m.ctrl != p && !m.blank).map(|m| self.def(m.card).r.mill_more).sum() }
    // --- names2
    /// ... and so many times as many.
    pub(super) fn mills_times(&self, p: u8) -> i32 { self.bf.iter().filter(|m| m.ctrl != p && !m.blank).map(|m| self.def(m.card).r.mill_times).filter(|&n| n > 1).fold(1, |a, n| (a * n).min(1000)) }
    /// A spell of p's was countered by something of `by`'s.
    pub(super) fn foiled(&mut self, by: u8, p: u8) {
        if by == p { return }
        let v = self.plain_view(self.deck(by).commander, by);
        self.emit(Ev::Foils, v, by);
    }
    /// The permanent at i has become a target: an illusion is sacrificed.
    pub(super) fn shatters(&mut self, i: usize) -> bool {
        if !self.bf[i].shapes.iter().any(|s| s.frail) || self.bf[i].blank || !self.sacrificable(i) { return false }
        say!(self, "    {} became a target and is sacrificed", self.def(self.bf[i].card).name);
        self.leave(i, How::Sacrifice);
        true
    }
    /// A copy that has kept what its own card says about the legend rule (Sakashima).
    pub(super) fn keeps_many(&self, i: usize) -> bool {
        self.bf.iter().any(|m| m.ctrl == self.bf[i].ctrl && !m.blank && m.orig.is_some_and(|o| { let r = &self.def(o).r; r.keeps_many && r.many.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id)) }))
    }
    /// Triggers for everything that has become untapped.
    pub(super) fn woken(&mut self) {
        let up: Vec<(View, u8, u8)> = (0..self.bf.len()).filter(|&i| self.bf[i].woke > 0).map(|i| (self.view(i), self.bf[i].ctrl, self.bf[i].woke)).collect();
        for m in &mut self.bf { m.woke = 0 }
        for (v, q, n) in up { for _ in 0..n { self.emit(Ev::Woke, v, q) } }
    }

    // ---- borrowed abilities
    /// The cards whose activated abilities the permanent at i has besides its own (Marvin).
    fn others_cards(&self, i: usize) -> Vec<CardId> {
        let m = &self.bf[i];
        let Some(f) = self.def(m.card).r.apes.as_ref().filter(|_| !m.blank) else { return vec![] };
        let mut out: Vec<CardId> = (0..self.bf.len()).filter(|&j| j != i && !self.bf[j].blank && self.bf[j].card != m.card && self.fits_at(f, j, m.ctrl, m.id)).map(|j| self.bf[j].card).collect();
        out.sort();
        out.dedup();
        out
    }
    pub(super) fn aped(&self, i: usize) -> Vec<(CardId, &'static Act)> {
        self.others_cards(i).into_iter().filter(|&k| self.def(k).r.apes.is_none()).flat_map(|k| self.def(k).r.act.iter().filter(|a| a.zone == Zone::Battlefield && a.loyalty.is_none()).map(move |a| (k, a))).collect()
    }
    /// The best plain mana ability among the borrowed ones.
    pub(super) fn borrowed_mana(&self, i: usize) -> Option<&'static ManaAb> {
        let own = self.def(self.bf[i].card);
        let mut of = if own.r.mana_too && own.r.apes.is_some() { self.others_cards(i) } else { vec![] };
        for m in self.bf.iter().filter(|m| !m.blank && !m.kept.is_empty()) {
            let r = &self.def(m.card).r;
            if r.mana_too && r.lend_kept.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id)) { of.extend(m.kept.iter().map(|k| k.0).filter(|&k| self.def(k).types & CREATURE != 0)) }
        }
        let plain = |a: &&ManaAb| !(a.sac || a.feed || a.exert || a.abil_only || a.taps_creature || a.per_charge || a.wears || a.wanes || a.minus || a.each) && a.filter.is_none() && a.burst.is_none() && a.count.is_none() && a.per.is_none() && a.cond.is_none() && a.among.is_none()
            && a.toll == 0 && a.energy == 0 && a.charge == 0 && a.fee == 0 && a.life == 0 && a.mill == 0 && a.only.is_none() && !["opp", "own", "lands", "gates", "fallen", "devotion", "H"].contains(&a.c.as_str());
        of.into_iter().flat_map(|k| self.def(k).r.mana.iter()).filter(plain).max_by_key(|a| (a.n, a.c == "any", a.c.len()))
    }

    // ---- numbers
    /// When it happened that `it` entered (died, was milled).
    fn wave_of(&self, ev: Ev, it: &View) -> Option<u32> {
        self.named.log.iter().rev().find(|(e, v, _)| *e == ev && if it.id != 0 { v.id == it.id } else { v.card == it.card }).map(|x| x.2)
    }
    fn together(&self, ev: Ev, f: &Filter, c: &Ctx) -> Vec<View> {
        let Some(w) = self.wave_of(ev, &c.it) else { return vec![] };
        self.named.log.iter().filter(|(e, v, k)| *e == ev && *k == w && self.fits(f, v, c.ctrl, c.src.id)).map(|x| x.1).collect()
    }
    pub(super) fn named_num(&self, n: &Num, c: &Ctx) -> i32 {
        match n {
            // --- names3
            Num::BeastMana => self.named.more.beasts,
            Num::TopTo(n) => { let mut sum = 0; let mut k = 0; for &c in self.pl[c.ctrl as usize].library.iter().rev() { if sum >= *n { break } sum += self.def(c).mv; k += 1 } k }
            // --- names2
            Num::Stormed => { let end = self.past.iter().rposition(|(e, v)| *e == Ev::Cast && v.card == c.it.card && v.ctrl == c.it.ctrl).unwrap_or(self.past.len()); self.past[..end].iter().filter(|(e, _)| *e == Ev::Cast).count() as i32 }
            Num::OppExcess => self.opps(c.ctrl).into_iter().map(|q| self.named.over[q as usize & 7]).sum(),
            Num::OppGyTypes => self.opps(c.ctrl).into_iter().flat_map(|q| self.pl[q as usize].gy.iter()).fold(0u8, |a, &k| a | self.def(k).types & !BASIC).count_ones() as i32,
            Num::Came(ev, power, f) => { let v = self.together(*ev, f, c); if *power { v.iter().map(|v| v.p).sum::<i32>().max(0) } else { v.len() as i32 } }
            Num::BeforePast(f) => {
                let casts: Vec<&View> = self.past.iter().filter(|(e, v)| *e == Ev::Cast && v.ctrl == c.ctrl).map(|x| &x.1).collect();
                let end = casts.iter().rposition(|v| v.card == c.it.card).unwrap_or(casts.len());
                casts[..end].iter().filter(|v| self.fits(f, v, c.ctrl, c.src.id)).count() as i32
            }
            Num::Spent => if self.unpaid { 0 } else { self.named.spent },
            Num::Speed => self.named.speed[c.ctrl as usize & 7] as i32,
            Num::Equips => self.named.equips[c.ctrl as usize & 7] as i32,
            Num::ExileMv => self.pl.iter().flat_map(|q| q.gone.iter().copied().chain(q.exile.iter().map(|e| e.card)).chain(q.suspended.iter().map(|e| e.0)).chain(q.void.iter().copied())).chain(self.bf.iter().flat_map(|m| m.kept.iter().map(|k| k.0).chain(m.hidden))).map(|k| self.def(k).mv).max().unwrap_or(0),
            _ => 0,
        }
    }
    /// The end step of p's turn: that was the last one (Final Fortune).
    pub(super) fn last_ends(&mut self, p: u8) {
        let Some(k) = self.named.last.iter().position(|x| *x == (p, true)) else { return };
        self.named.last.remove(k);
        let mut c = self.ctx(p, self.plain_view(self.deck(p).commander, p));
        self.apply(&LOSE, &mut c);
    }

    // ---- effects
    pub(super) fn apply_named(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::Rampage => {
                self.named.furies.push(me);
                for m in self.bf.iter_mut().filter(|m| m.ctrl != me && m.types & CREATURE != 0) { m.goaded |= 1 << me }
                say!(self, "    until {}'s next turn everybody else's creatures attack, and somebody else if they can", self.name(me));
            }
            Fx::TapOr { fx } => {
                let q = c.that;
                let Some(i) = self.idx(c.it.id).filter(|&i| !self.bf[i].tapped) else { return self.run(fx, c) };
                let title = format!("Tap {}?", self.def(self.bf[i].card).name);
                // (what makes mana in its own turn and a big blocker stay untapped; no trial: whole crowds enter at once)
                let (m, own) = (&self.bf[i], self.active == q);
                let stays = own && self.def(m.card).makes_mana() && !(m.types & CREATURE != 0 && m.sick) || m.types & CREATURE != 0 && m.p + m.t >= 8 && !own;
                if self.choose_may(q, &title, about, |_| !stays) {
                    say!(self, "    {} taps {}", self.name(q), self.def(c.it.card).name);
                    self.bf[i].tapped = true;
                } else { self.run(fx, c) }
            }
            Fx::PayUpTo { most, fx } => {
                let most = self.num(most, c).clamp(0, 99);
                let pay = |k: i32| Cost { g: k as u8, ..Cost::default() };
                let n = (1..=most).take_while(|&k| self.can_pay(me, &pay(k), None, 0)).last().unwrap_or(0);
                if n == 0 { return }
                let (that, it, src, amount) = (c.that, c.it, c.src, c.n);
                let of: Vec<i32> = (0..=n).collect();
                let k = self.choose_number(me, "Pay how much for X?", about, &of, |g| n as usize * g.try_each(me, 2, |g, k| if k == 1 { g.pay(me, &pay(n), None, 0); let mut c = Ctx { that, it, n: amount, x: n, ..g.ctx(me, src) }; g.run(fx, &mut c) })) as i32;
                if k == 0 { return }
                self.pay(me, &pay(k), None, 0);
                say!(self, "    {} pays {k}", self.name(me));
                c.x = k;
                self.run(fx, c);
            }
            Fx::Nauseam => loop {
                let q = &self.pl[me as usize];
                if q.library.is_empty() || self.over || !q.alive { return }
                // (what the pilot has left has to outlive the dearest card of the deck and the next round of attacks)
                let dear = q.library.iter().map(|&k| self.def(k).mv).max().unwrap_or(0);
                let go = q.life > dear + 14 && q.library.len() > 12 && q.hand.len() < 14;
                if !self.choose_may(me, "Reveal another card, put it into your hand and lose life equal to its mana value?", about, |_| go) { return }
                let Some(k) = self.pop_top(me) else { return };
                let n = self.def(k).mv;
                say!(self, "    reveals {}: {n} life", self.def(k).name);
                self.pl[me as usize].hand.push(k);
                self.lose_life(me, n);
                if self.pl[me as usize].life <= 0 && !self.cant_be_out(me) { return }
            },
            Fx::Mirage { f, stays } => {
                let id = c.src.id;
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].id != id && g.fits_at(f, i, me, id) && g.targetable(i, me)).collect::<Vec<_>>();
                let mut of: Vec<u32> = ok(self).into_iter().map(|i| self.bf[i].id).collect();
                if self.idx(id).is_none() || of.is_empty() { self.pl[me as usize].no_target = true; return }
                if !self.is_human(me) {
                    of.sort_by(|&a, &b| { let v = |x: u32| self.perm_value(self.idx(x).unwrap()); v(b).total_cmp(&v(a)) });
                    let mut seen = vec![];
                    of.retain(|&x| { let k = self.bf[self.idx(x).unwrap()].card; !seen.contains(&k) && { seen.push(k); true } });
                    of.truncate(6);
                }
                let stays = *stays;
                let is = |g: &mut Game, x: u32| if let Some(j) = g.idx(x) { let m = &g.bf[j]; let (card, common, imprint) = (m.card, m.common, m.imprint); g.becomes(id, card, common, imprint, !stays) };
                let k = self.ask_each(me, "Become a copy of which #?", about, of.len(), |_, k| Pick::Perm(of[k]), |g, k| { is(g, of[k]); if g.active == me && g.phase == Phase::Main1 { g.attack_now() } g.end_copies() });
                let Some(i) = self.idx(of[k]).and_then(|i| self.targeted(i, me)) else { return };
                let x = self.bf[i].id;
                is(self, x);
            }
            Fx::ForCame { f, fell, fx } => {
                let all = self.together(if *fell { Ev::Die } else { Ev::Enter }, f, c);
                for v in all {
                    let was = c.it;
                    c.it = self.idx(v.id).map_or(v, |i| self.view(i));
                    self.run(fx, c);
                    c.it = was;
                }
            }
            Fx::RaiseSunk { f } => {
                let mut of: Vec<CardId> = self.together(Ev::Sunk, f, c).into_iter().map(|v| v.card).filter(|k| self.pl[me as usize].gy.contains(k)).collect();
                of.sort();
                of.dedup();
                let k = self.choose_card(me, "Put which # onto the battlefield?", about, false, &of, |g| (0..of.len()).max_by(|&a, &b| { let v = |k: usize| { let d = g.def(of[k]); d.engine + (d.p + d.t) as f32 }; v(a).total_cmp(&v(b)) }));
                let Some(card) = k.map(|k| of[k]) else { return };
                let Some(i) = self.pl[me as usize].gy.iter().rposition(|&x| x == card) else { return };
                self.pl[me as usize].gy.remove(i);
                say!(self, "    puts {} onto the battlefield", self.def(card).name);
                self.enter(card, me, me, 0, false, false, None);
            }
            Fx::Quiet { to } => for id in self.aim_perms(Some(0), "The abilities of which #?", to, c) {
                let Some(i) = self.idx(id) else { continue };
                say!(self, "    abilities of {} can't be activated this turn", self.def(self.bf[i].card).name);
                (self.bf[i].quiet, self.bf[i].stilled) = (true, true);
            },
            Fx::ScryBy { n } => { let n = self.num(n, c).clamp(0, 30); self.scry(me, n, c.src.card) }
            Fx::Rack => {
                let hand = self.pl[me as usize].hand.clone();
                let of: Vec<Pick> = hand.iter().map(|&k| Pick::Hand(k)).collect();
                let most = hand.len().min(self.pl[me as usize].library.len());
                // whatever is worth less than an unknown card
                let bad = |g: &Game| {
                    let mut v: Vec<(f32, usize)> = (0..hand.len()).map(|k| (g.want(me, hand[k]) + g.combo_keep(me, hand[k]), k)).filter(|x| x.0 < 1.5).collect();
                    v.sort_by(|a, b| a.0.total_cmp(&b.0));
                    v.truncate(most);
                    v.into_iter().map(|x| x.1).collect::<Vec<_>>()
                };
                let mut v = if self.is_human(me) { self.choose_some(me, "Exchange which cards for as many from the top of your library?", about, &of, 0, most, bad) } else { bad(self) };
                v.sort();
                let mut cards: Vec<CardId> = v.iter().rev().map(|&k| self.pl[me as usize].hand.remove(k)).collect();
                let n = cards.len();
                for _ in 0..n { if let Some(k) = self.pop_top(me) { self.pl[me as usize].hand.push(k) } }
                say!(self, "    exchanges {n} cards with the top of the library");
                // (what comes on top first is drawn last)
                while !cards.is_empty() {
                    let k = if cards.len() == 1 { 0 } else { self.choose_card(me, "Which card next onto your library? The last one lies on top", about, false, &cards, |g| (0..cards.len()).min_by(|&a, &b| g.want(me, cards[a]).total_cmp(&g.want(me, cards[b])))).unwrap_or(0) };
                    let card = cards.remove(k);
                    self.pl[me as usize].library.push(card);
                }
            }
            Fx::TryTop { burn } => {
                let Some(card) = self.pop_top(me) else { return self.scorch(me, *burn, c) };
                say!(self, "    exiles {}", self.def(card).name);
                let d = self.def(card);
                let until = self.turn;
                self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: me, any: false, by: 0 });
                let at = |g: &Game| g.pl[me as usize].exile.iter().rposition(|e| e.card == card && e.until == until);
                let can = |g: &Game| at(g).and_then(|k| { let xs: Vec<i32> = if d.cost.x > 0 { (0..=12).rev().collect() } else { vec![d.plain_x(), 0, 1] }; xs.into_iter().map(|x| Action::Cast(From::Exile(k), x)).find(|&a| g.legal(me, a)) });
                let way = if d.types & LAND != 0 { None } else { can(self) };
                let (src, n) = (c.src, *burn);
                let k = if way.is_none() { 1 } else { self.ask_each(me, &format!("Cast {}?", d.name), about, 2, |_, k| yes_no(k), |g, k| if k == 0 { g.act(me, way.unwrap()) } else { let c = g.ctx(me, src); g.scorch(me, n, &c) }) };
                if k == 0 { self.act(me, way.unwrap()) }
                if let Some(k) = at(self).filter(|_| k == 1) { self.pl[me as usize].exile.remove(k); self.pl[me as usize].gone.push(card) }
                if k == 1 { self.scorch(me, *burn, c) }
            }
            Fx::Sap { n } => {
                let n = self.num(n, c);
                let all: i32 = self.opps(me).into_iter().map(|q| self.hit_player(q, n, &c.src, false)).sum();
                say!(self, "    {n} damage to each opponent, {all} life for {}", self.name(me));
                self.gain(me, all);
            }
            Fx::LastTurn => {
                say!(self, "    {} takes an extra turn after this one, and loses at the end of it", self.name(me));
                self.extra_turns.push(me);
                self.named.last.push((me, false));
            }
            Fx::Repeat { fx } => for _ in 0..60 {
                self.done = 0;
                self.run(fx, c);
                if self.done == 0 || self.over { break }
            },
            Fx::CopyTimes { n } => { let n = self.num(n, c).clamp(0, 40); self.spell_copies(me, c.it.card, c.n, n) }
            Fx::Vast { n } => for q in std::iter::once(me).chain(self.opps(me)).collect::<Vec<_>>() {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(q)).collect();
                for (title, kind) in [("Put which land card into your hand?", LAND), ("Put which instant or sorcery card into your hand?", INSTANT | SORCERY)] {
                    let of: Vec<usize> = (0..seen.len()).filter(|&k| self.def(seen[k]).types & kind != 0).collect();
                    let cards: Vec<CardId> = of.iter().map(|&k| seen[k]).collect();
                    let k = self.choose_card(q, title, about, true, &cards, |g| (0..cards.len()).max_by(|&a, &b| g.want(q, cards[a]).total_cmp(&g.want(q, cards[b]))));
                    let Some(k) = k else { continue };
                    let card = seen.remove(of[k]);
                    say!(self, "    {} takes {}", self.name(q), self.def(card).name);
                    self.pl[q as usize].hand.push(card);
                }
                self.to_bottom(q, seen);
            },
            _ => {}
        }
    }
    /// The effects of the second half.
    pub(super) fn apply_names(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        let w = self.weights(me);
        match fx {
            Fx::Connives { n, to } => {
                let n = self.num(n, c).clamp(0, 60);
                for id in self.sel_perms(Some(0), to, c) {
                    let Some(i) = self.idx(id) else { continue };
                    let q = self.bf[i].ctrl;
                    say!(self, "    {} connives {n}", self.def(self.bf[i].card).name);
                    // --- named6
                    self.sharp_mind(q);
                    self.draw(q, n);
                    let k = (n as usize).min(self.pl[q as usize].hand.len());
                    let v = if self.is_human(q) {
                        let of: Vec<Pick> = self.pl[q as usize].hand.iter().map(|&c| Pick::Hand(c)).collect();
                        self.choose_some(q, &format!("Discard {k} cards"), about, &of, k, k, |g| g.worst(q, k))
                    } else { self.worst(q, k) };
                    let more = v.iter().filter(|&&k| self.def(self.pl[q as usize].hand[k]).types & LAND == 0).count() as i32;
                    self.discard_these(q, v);
                    if let Some(i) = self.idx(id) { self.add_counters(i, more) }
                }
            }
            Fx::Convoked { fx } => {
                let (card, ids) = self.named.convoked.clone();
                if card != c.src.card { return }
                for id in ids { if let Some(i) = self.idx(id) { c.it = self.view(i); self.run(fx, c) } }
            }
            Fx::Gate => {
                let top = self.alive().into_iter().map(|q| self.pl[q as usize].life).max().unwrap_or(0);
                let of: Vec<u8> = self.alive().into_iter().filter(|&q| self.pl[q as usize].life == top).collect();
                let q = self.choose_player(me, "Whose creatures can't block it?", about, &of, |_| of.iter().copied().max_by(|&a, &b| (a != me).cmp(&(b != me)).then(w[a as usize].total_cmp(&w[b as usize]))));
                let Some(q) = q else { return };
                let Some(i) = self.choose_perm(me, "Which creature can't be blocked?", about, false, |g| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect(), |g| {
                    (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me) && g.bf[i].ctrl == me && g.can_attack(&g.bf[i])).max_by_key(|&i| g.bf[i].p)
                }) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {} can't be blocked by creatures of {}", self.def(self.bf[i].card).name, self.name(q));
                self.bf[i].past |= 1 << q;
            }
            Fx::Brisk { to } => for id in self.sel_perms(Some(0), to, c) { if let Some(i) = self.idx(id) { self.bf[i].brisk = true } },
            Fx::Nab => {
                let id = c.it.id;
                if self.idx(id).is_none_or(|i| self.bf[i].ctrl == me) || !self.before_theft(id, me, false) { return }
                let Some(i) = self.idx(id) else { return };
                self.take_control(i, me);
                self.named.nabbed.push((id, me, self.turn));
            }
            Fx::Weld => {
                let mut all: Vec<(f32, u32, CardId)> = vec![];
                for i in 0..self.bf.len() {
                    let (m, q) = (&self.bf[i], self.bf[i].ctrl);
                    if m.types & ARTIFACT == 0 || !self.targetable(i, me) { continue }
                    let mut of: Vec<CardId> = self.pl[q as usize].gy.iter().copied().filter(|&k| self.def(k).types & ARTIFACT != 0).collect();
                    of.sort();
                    of.dedup();
                    for k in of {
                        let d = self.card_worth(k) - self.perm_value(i);
                        all.push((if q == me { d } else { -d * w[q as usize] }, m.id, k));
                    }
                }
                all.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
                if !self.is_human(me) { all.truncate(6) }
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| {
                    let (_, id, card) = all[k];
                    let Some(i) = g.idx(id) else { return };
                    let q = g.bf[i].ctrl;
                    let Some(at) = g.pl[q as usize].gy.iter().rposition(|&x| x == card) else { return };
                    g.pl[q as usize].gy.remove(at);
                    if g.sacrificable(i) { g.leave(i, How::Sacrifice) }
                    g.place = Some(Place::Graveyard);
                    g.enter(card, q, q, 0, false, false, None);
                };
                let k = self.ask_each(me, "Which artifact for which card of its controller's graveyard?", about, all.len(), |g, k| Pick::Perm(all[k].1).with(format!("for {}", g.def(all[k].2).name)), go);
                let (_, id, card) = all[k];
                let Some(i) = self.idx(id).and_then(|i| self.targeted(i, me)) else { return };
                say!(self, "    {} for {}", self.def(self.bf[i].card).name, self.def(card).name);
                go(self, k);
            }
            Fx::Genesis { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                let mut kinds = seen.clone();
                kinds.sort();
                kinds.dedup();
                let mut of: Vec<(CardId, bool)> = kinds.iter().filter(|&&k| self.def(k).types & LAND != 0).map(|&k| (k, true)).collect();
                of.extend(kinds.iter().map(|&k| (k, false)));
                let hint = |g: &Game| {
                    let v = |&(k, field): &(CardId, bool)| if field { 1.5 + if g.lands(me) < 6 { 2.0 } else { 0.0 } + 0.1 * g.want(me, k) } else { g.want(me, k) + g.combo_gain(me, k) };
                    (0..of.len()).max_by(|&a, &b| v(&of[a]).total_cmp(&v(&of[b]))).unwrap_or(0)
                };
                let k = self.ask_by(me, "Which card?", about, of.len(), |_, k| Pick::Card(of[k].0).with(if of[k].1 { "onto the battlefield tapped" } else { "to hand" }), hint);
                let (card, field) = of[k];
                seen.remove(seen.iter().position(|&x| x == card).unwrap());
                if field {
                    say!(self, "    {} enters tapped", self.def(card).name);
                    self.place = Some(Place::Library);
                    self.enter(card, me, me, 0, true, false, None);
                } else { say!(self, "    {} takes a card", self.name(me)); self.pl[me as usize].hand.push(card) }
                self.to_bottom(me, seen);
            }
            Fx::Part => {
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let worth = |g: &Game, i: usize| g.riddance(i, me, &w);
                let first = self.choose_perm(me, "Return which creature?", about, false, |g| { let all = ok(g); all.iter().copied().filter(|&i| all.iter().any(|&j| g.bf[j].ctrl != g.bf[i].ctrl)).collect() }, |g| {
                    let all = ok(g);
                    all.iter().copied().filter(|&i| all.iter().any(|&j| g.bf[j].ctrl != g.bf[i].ctrl)).max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))
                });
                let Some(i) = first else { self.pl[me as usize].no_target = true; return };
                let (a, q) = (self.bf[i].id, self.bf[i].ctrl);
                let other = |g: &Game| ok(g).into_iter().filter(|&j| g.bf[j].ctrl != q).collect::<Vec<_>>();
                let Some(j) = self.choose_perm(me, "And which creature of another player?", about, false, other, |g| other(g).into_iter().max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))) else { return };
                let b = self.bf[j].id;
                let ids: Vec<u32> = [a, b].into_iter().filter(|&id| self.idx(id).and_then(|i| self.targeted(i, me)).is_some()).collect();
                self.go_together(&ids, How::Bounce, true);
            }
            Fx::Bidding => {
                let all = self.by_turn(self.alive());
                let mut named: Vec<String> = vec![];
                for &q in &all {
                    let of: Vec<CardId> = self.pl[q as usize].gy.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0).collect();
                    let kinds = self.card_kinds(&of);
                    if kinds.is_empty() { continue }
                    let worth = |m: u128| of.iter().enumerate().take(128).filter(|(i, _)| m >> i & 1 == 1).map(|(_, &k)| 0.1 + self.card_worth(k)).sum::<f32>();
                    let best = (0..kinds.len()).max_by(|&a, &b| worth(kinds[a].1).total_cmp(&worth(kinds[b].1))).unwrap();
                    let k = self.ask_by(q, "Choose a creature type", about, kinds.len(), |_, k| Pick::Text(format!("{} ({})", kinds[k].0, kinds[k].1.count_ones())), |_| best);
                    say!(self, "    {} chooses {}", self.name(q), kinds[k].0);
                    named.push(kinds[k].0.clone());
                }
                let mut back: Vec<(CardId, u8)> = vec![];
                for &q in &all {
                    let of: Vec<CardId> = self.pl[q as usize].gy.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0).collect();
                    let m = self.card_kinds(&of).iter().filter(|x| named.contains(&x.0)).fold(0, |a, x| a | x.1) | of.iter().enumerate().take(128).filter(|(_, &k)| !named.is_empty() && self.def(k).kw & CHANGELING != 0).fold(0, |a, (i, _)| a | 1u128 << i);
                    for (i, &k) in of.iter().enumerate().take(128) {
                        if m >> i & 1 == 0 { continue }
                        let l = &mut self.pl[q as usize].gy;
                        if let Some(at) = l.iter().position(|&x| x == k) { l.remove(at); back.push((k, q)) }
                    }
                }
                for (k, q) in back { self.place = Some(Place::Graveyard); self.enter(k, q, q, 0, false, false, None); }
            }
            Fx::Misfortune => {
                let all = self.by_turn(self.alive());
                let of: Vec<i32> = (0..=60).collect();
                let mut said: Vec<(u8, i32)> = vec![];
                for &q in &all {
                    // (a new hand is worth a little life, a full one isn't given away)
                    let h = &self.pl[q as usize];
                    let wants = h.hand.len() <= 4 && h.library.len() > 10 && h.life > 7;
                    let most = (h.life / 6).clamp(1, 5) as usize;
                    let k = if wants { 1 + self.rng.below(most) } else { 0 };
                    said.push((q, self.choose_number(q, "Choose a number in secret", about, &of, |_| k) as i32));
                }
                let (hi, lo) = (said.iter().map(|x| x.1).max().unwrap_or(0), said.iter().map(|x| x.1).min().unwrap_or(0));
                say!(self, "    {}", said.iter().map(|x| format!("{}: {}", self.name(x.0), x.1)).collect::<Vec<_>>().join(", "));
                for &(q, n) in &said { if n == hi && n > 0 { self.dmg_player(q, n, &c.src, false) } }
                let new: Vec<u8> = said.iter().filter(|x| x.1 != lo).map(|x| x.0).collect();
                for &q in &new { self.discard_hand(q); self.draw(q, 7) }
            }
            Fx::Spotlight => {
                let all = self.by_turn(self.opps(me));
                let mut fame = vec![];
                let mut fortunes = 0;
                for q in all {
                    // (without a creature fame costs nothing; one small creature is less than a card and a Treasure)
                    let top = self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).map(|m| m.p).max();
                    let yes = top.is_none_or(|p| p <= 2);
                    let k = self.ask_by(q, "Fame or fortune?", about, 2, |_, k| Pick::Text(["Fame: they have a creature of yours until end of turn", "Fortune: they draw a card and get a Treasure"][k].into()), |_| !yes as usize);
                    say!(self, "    {} chooses {}", self.name(q), ["fame", "fortune"][k]);
                    if k == 0 { fame.push(q) } else { fortunes += 1 }
                }
                let mut ids = vec![];
                for q in fame {
                    let mine = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                    if let Some(i) = self.choose_perm(me, "Which creature do you take?", about, false, mine, |g| mine(g).into_iter().max_by(|&a, &b| (g.bf[a].p as f32 + 0.2 * g.perm_value(a)).total_cmp(&(g.bf[b].p as f32 + 0.2 * g.perm_value(b))))) { ids.push(self.bf[i].id) }
                }
                for id in ids {
                    if !self.before_theft(id, me, true) { continue }
                    let Some(i) = self.idx(id) else { continue };
                    say!(self, "    {} takes {} until end of turn", self.name(me), self.def(self.bf[i].card).name);
                    self.claim(i, me, true);
                    self.bf[i].wake();
                    self.bf[i].lend(HASTE, false);
                }
                for _ in 0..fortunes { self.draw(me, 1); self.enter(self.db.treasure, me, me, 0, false, false, None); }
            }
            Fx::Wild => {
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let worth = |g: &Game, i: usize| g.bf[i].p as f32 + 0.5 * g.def(g.bf[i].card).engine;
                let Some(i) = self.choose_perm(me, "Copy which creature?", about, false, ok, |g| ok(g).into_iter().max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))) else { return };
                let id = self.bf[i].id;
                for _ in 0..20 {
                    let n = 1 + self.rng.below(20) as i32;
                    say!(self, "    rolls {n} (d20)");
                    if self.any.leaders { self.rolled(me, n) }
                    let Some(i) = self.idx(id) else { return };
                    let (card, own) = (self.bf[i].card, self.bf[i].shapes.iter().filter(|s| s.copied).cloned().collect::<Vec<_>>());
                    self.token_pt = self.bf[i].imprint.filter(|_| self.def(card).token).map(|x| x.0);
                    self.garb = Some(Box::new(events::Garb { shapes: own, common: true, ..Default::default() }));
                    self.enter_as(card, me, me, 0, true, false, Some(c.that), true);
                    if n < 15 || self.bf.len() > 150 || !self.choose_may(me, "Roll again?", about, |_| true) { return }
                }
            }
            Fx::Stash { whose } => for q in if matches!(whose, Sel::LowOpp) {
                // (a target opponent: for the pilot whoever is the greatest threat)
                let of = self.open_players(me, false);
                self.choose_player(me, "Whose library?", about, &of, |_| of.iter().copied().max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize]))).into_iter().collect()
            } else { self.players(whose, c) } {
                self.before_search_in(me, q);
                let own = q == me;
                if own && self.any.seeks && self.searched(me, ANYTHING.get_or_init(Filter::default), 1, about) { continue }
                let from = self.search_in(me, q);
                let mut all: Vec<CardId> = self.pl[q as usize].library[from..].to_vec();
                all.sort_by_key(|&k| (&self.def(k).name, k));
                all.dedup();
                let hues = self.deck(me).colors;
                let best = |g: &Game| {
                    // (what I can pay for; and their game without it)
                    let v = |k: CardId| { let d = g.def(k); if !own && (0..5).any(|i| d.cost.c[i] > 0 && hues >> i & 1 == 0) { -1.0 } else { g.want(me, k) + 0.3 * d.engine + if own { g.combo_gain(me, k) } else { 0.5 * g.combo_gain(q, k) } + if d.types & LAND != 0 { 0.0 } else { 0.1 * d.mv as f32 } } };
                    (0..all.len()).max_by(|&a, &b| v(all[a]).total_cmp(&v(all[b])))
                };
                let title = self.titled(me, || format!("{} library: exile which card? You may play it.", if own { "Your".into() } else { format!("{}'s", self.name(q)) }));
                if let Some(k) = self.choose_card(me, &title, about, false, &all, best) {
                    let card = all[k];
                    let l = &mut self.pl[q as usize].library;
                    let at = l.iter().rposition(|&x| x == card).unwrap();
                    l.remove(at);
                    say!(self, "    {} exiles a card of {} face down", self.name(me), self.name(q));
                    self.pl[me as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q, any: false, by: STASHED });
                }
                self.shuffle_library(q);
            },
            Fx::Airbend => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let keep = self.choose_perm(me, "Which creature stays?", about, true, of, |g| of(g).into_iter().filter(|&i| g.side(i) == me).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))).and_then(|i| self.targeted(i, me)).map(|i| self.bf[i].id);
                let all: Vec<(u32, CardId, u8, bool)> = (0..self.bf.len()).filter(|&i| self.bf[i].types & CREATURE != 0 && Some(self.bf[i].id) != keep).map(|i| { let v = self.view(i); (v.id, self.bf[i].real(), self.bf[i].owner, v.token) }).collect();
                say!(self, "    {} creatures are airbent", all.len());
                self.leave_together(&all.iter().map(|x| x.0).collect::<Vec<_>>(), How::Exile);
                for (id, card, q, token) in all {
                    if token || self.idx(id).is_some() { continue }
                    let l = &mut self.pl[q as usize].gone;
                    let Some(k) = l.iter().rposition(|&x| x == card) else { continue };
                    l.remove(k);
                    self.pl[q as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q, any: false, by: AIRBENT });
                }
                self.named.barred.push(me);
            }
            Fx::Mantle => {
                let Some(t) = self.bearer_of(c.src.id).filter(|&t| self.idx(t).is_some()) else { return };
                let j = self.idx(t).unwrap();
                let of: Vec<CardId> = self.pl[me as usize].gy.iter().copied().filter(|&k| self.def(k).r.equip.as_ref().is_some_and(|q| if q.aura.is_some() { self.wearable(q, j, me) && !q.harm } else { self.def(k).types & ARTIFACT != 0 })).collect();
                let v = self.choose_cards(me, "Return which cards, attached to it?", about, &of, 0, of.len(), |_| of.clone());
                for card in v {
                    let l = &mut self.pl[me as usize].gy;
                    let Some(k) = l.iter().rposition(|&x| x == card) else { continue };
                    l.remove(k);
                    say!(self, "    returns {}", self.def(card).name);
                    self.place = Some(Place::Graveyard);
                    let aura = self.def(card).r.equip.as_ref().is_some_and(|q| q.aura.is_some());
                    if aura { self.aura_to = Some(t) }
                    let id = self.enter(card, me, me, 0, false, false, None);
                    self.aura_to = None;
                    if let (false, Some(i)) = (aura, self.idx(id)) { self.bf[i].attached = t }
                    self.refresh();
                }
            }
            Fx::FitOut => {
                let gear = |g: &Game, t: u32| -> Vec<u32> {
                    let Some(j) = g.idx(t) else { return vec![] };
                    (0..g.bf.len()).filter(|&i| i != j && g.bf[i].ctrl == me && !g.bf[i].blank && g.bf[i].attached != t && g.def(g.bf[i].card).r.equip.as_ref().is_some_and(|q|
                        if q.aura.is_some() { !q.bestow && g.bf[i].attached != 0 && g.wearable(q, j, me) } else { g.bf[j].types & CREATURE != 0 && (g.bf[i].types & CREATURE == 0) && !g.guarded(j, g.def(g.bf[i].card).colors, ARTIFACT) })).map(|i| g.bf[i].id).collect()
                };
                // (an Aura that is meant for somebody else stays where it is)
                let fit = |g: &Game, t: u32| gear(g, t).into_iter().filter(|&x| g.idx(x).is_some_and(|i| { let q = g.def(g.bf[i].card).r.equip.as_ref().unwrap(); !q.harm && (q.aura.is_none() || g.bf[i].attached == 0 || g.idx(g.bf[i].attached).is_some_and(|k| g.bf[k].ctrl == me)) })).collect::<Vec<_>>();
                let mut of: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.targetable(i, me) && !gear(self, self.bf[i].id).is_empty() && (self.is_human(me) || self.bf[i].ctrl == me)).map(|i| (-self.perm_value(i) - if self.can_attack(&self.bf[i]) { 5.0 } else { 0.0 }, self.bf[i].id)).collect();
                of.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
                if !self.is_human(me) { of.truncate(4) }
                if of.is_empty() { return }
                let n = of.len();
                let go = |g: &mut Game, k: usize| if let Some(x) = of.get(k) { for e in fit(g, x.1) { if let Some(i) = g.idx(e) { g.bf[i].attached = x.1 } } g.refresh() };
                let k = self.ask_by(me, "Attach Auras and Equipment to which permanent?", about, n + 1, |_, k| or_none(of.get(k).map(|x| Pick::Perm(x.1))), |g| g.best_for_attack(me, n + 1, go));
                let Some(t) = of.get(k).and_then(|x| self.idx(x.1)).and_then(|i| self.targeted(i, me)).map(|i| self.bf[i].id) else { return };
                let all = gear(self, t);
                let v = self.choose_perms(me, "Which of your Auras and Equipment?", about, |_| all.clone(), 0, all.len(), |g| fit(g, t));
                for e in v { if let Some(i) = self.idx(e) { say!(self, "    attaches {}", self.def(self.bf[i].card).name); self.bf[i].attached = t } }
                self.refresh();
            }
            Fx::Gild => if let Some(i) = self.idx(c.it.id) {
                say!(self, "    {} is a Treasure now", self.def(self.bf[i].card).name);
                self.bf[i].shapes.push(blocks::Shape { gild: true, lasting: true, ..Default::default() });
                (self.bf[i].attacking, self.bf[i].blocking) = (None, false);
            },
            Fx::PoisonTo { n } => { let q = c.that; let d = n - self.pl[q as usize].poison; if d > 0 { self.poison(q, d); say!(self, "    {} has {} poison counters", self.name(q), self.pl[q as usize].poison) } }
            Fx::Pawprints { n, of } => {
                // (every way to spend them all, or nearly)
                let mut ways: Vec<Vec<i32>> = vec![vec![]];
                for (cost, _) in of { ways = ways.into_iter().flat_map(|w| { let left = n - w.iter().zip(of).map(|(k, m)| k * m.0).sum::<i32>(); (0..=left / cost).map(move |k| { let mut v = w.clone(); v.push(k); v }) }).collect() }
                let spent = |w: &Vec<i32>| w.iter().zip(of).map(|(k, m)| k * m.0).sum::<i32>();
                let person = self.is_human(me);
                ways.retain(|w| if person { spent(w) > 0 } else { spent(w) + 1 >= *n });
                ways.sort_by_key(|w| (-spent(w), w.iter().rev().map(|k| -k).collect::<Vec<_>>()));
                let go = |g: &mut Game, w: &Vec<i32>, c: &mut Ctx| for (k, m) in w.iter().zip(of) { for _ in 0..*k { g.run(&m.1, c); g.settle() } };
                let words: Vec<String> = of.iter().map(|m| self.words(&m.1)).collect();
                let told = |w: &Vec<i32>| w.iter().zip(&words).filter(|x| *x.0 > 0).map(|(k, m)| if *k == 1 { m.clone() } else { format!("{k} times: {m}") }).collect::<Vec<_>>().join("; ");
                let show = |_: &Game, k: usize| Pick::Text(told(&ways[k]));
                let base = Game::again(c);
                let k = self.ask_each(me, "Which modes?", about, ways.len(), show, |g, k| go(g, &ways[k], &mut Game::again(&base)));
                say!(self, "    modes: {}", told(&ways[k]));
                let way = ways[k].clone();
                for (k, m) in way.iter().zip(of) { for _ in 0..*k { self.run(&m.1, c); if self.over { return } } }
            }
            Fx::OneEach => {
                let mut stay = vec![];
                for q in self.by_turn(self.alive()) {
                    let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                    let sign = if q == me { 1.0 } else { -1.0 };
                    if let Some(i) = self.choose_perm(me, "Which creature stays?", about, false, all, |g| all(g).into_iter().max_by(|&a, &b| (sign * g.perm_value(a)).total_cmp(&(sign * g.perm_value(b))))) { stay.push(self.bf[i].id) }
                }
                let gone: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].types & CREATURE != 0 && !stay.contains(&self.bf[i].id) && self.sacrificable(i)).map(|i| self.bf[i].id).collect();
                self.go_together(&gone, How::Sacrifice, true);
            }
            Fx::Chant => {
                let of = self.open_players(me, true);
                let q = self.choose_player(me, "Who can't cast spells this turn?", about, &of, |g| if g.active != me { Some(g.active) } else {
                    // (whoever has the most mana left for an answer)
                    of.iter().copied().filter(|&q| q != me && !g.pl[q as usize].hand.is_empty()).max_by_key(|&q| g.mana_available(q)).or(of.iter().copied().find(|&q| q != me))
                });
                if let Some(q) = q { say!(self, "    {} can't cast spells this turn", self.name(q)); self.pl[q as usize].sealed = true }
                if c.x >= 1 { say!(self, "    no creature can attack this turn"); self.named.becalmed = true }
            }
            Fx::Replay { free } => {
                let card = if *free { let Some(k) = self.tossed else { return }; k } else { c.it.card };
                let Some(k) = self.pl[me as usize].gy.iter().rposition(|&x| x == card) else { return };
                if *free {
                    self.pl[me as usize].gy.remove(k);
                    if !self.cast_one(me, &mut vec![(card, me)], 999, After::Graveyard) { self.pl[me as usize].gy.push(card) }
                    return;
                }
                // (a spell that nobody can pay for any more this turn is better kept in the graveyard)
                let d = self.def(card);
                let use_it = if d.types & LAND != 0 { self.pl[me as usize].land_drops > 0 && self.active == me } else { self.can_pay(me, &d.cost, Some(&self.card_view(card, me)), 0) && (self.active == me || d.types & INSTANT != 0 || d.kw & FLASH != 0) };
                if !self.choose_may(me, &format!("Exile {} from your graveyard? You may play it this turn.", d.name), Some(card), |_| use_it) { return }
                self.pl[me as usize].gy.remove(k);
                self.pl[me as usize].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: me, any: false, by: 0 });
                say!(self, "    exiles {}, playable this turn", d.name);
            }
            Fx::Unbound => {
                self.before_search(me);
                let from = self.search_from(me);
                let of: Vec<CardId> = self.pl[me as usize].library[from..].iter().copied().filter(|&k| { let d = self.def(k); d.colors == 0 && d.types & LAND == 0 }).collect();
                let v = self.choose_cards(me, "Exile which cards? You may cast them this turn for nothing", about, &of, 0, of.len(), |_| of.clone());
                for card in v {
                    let l = &mut self.pl[me as usize].library;
                    let Some(k) = l.iter().rposition(|&x| x == card) else { continue };
                    l.remove(k);
                    self.pl[me as usize].exile.push(Playable { card, until: self.turn, burn: 0, free: true, owner: me, any: false, by: 0 });
                }
                self.shuffle_library(me);
            }
            Fx::Stiffen => if let Some(i) = self.idx(c.it.id) { self.bf[i].exerted = true },
            Fx::Split { n, most, f } => {
                let (n, most) = (self.num(n, c), self.num(most, c).max(1) as usize);
                if n <= 0 { return }
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & (CREATURE | PLANESWALKER) != 0 && g.targetable(i, me) && f.as_ref().is_none_or(|f| g.fits_at(f, i, me, c.src.id))).collect::<Vec<_>>();
                let need = |g: &Game, i: usize| if g.bf[i].types & CREATURE != 0 { (g.bf[i].t - g.bf[i].dmg).max(1) } else { g.bf[i].charge.max(1) };
                let hint = |g: &Game| -> Vec<u32> {
                    // (the best that die of it together)
                    let all: Vec<(usize, i32, f32)> = ok(g).into_iter().map(|i| (i, need(g, i), if g.bf[i].kw & INDESTRUCTIBLE != 0 && g.bf[i].types & CREATURE != 0 { -1.0 } else { g.riddance(i, me, &w) })).filter(|x| x.2 > 0.0).collect();
                    let mut best: (f32, Vec<u32>) = (0.0, vec![]);
                    for (k, a) in all.iter().enumerate() {
                        if a.1 > n { continue }
                        if a.2 > best.0 { best = (a.2, vec![g.bf[a.0].id]) }
                        if most > 1 { for b in &all[k + 1..] { if a.1 + b.1 <= n && a.2 + b.2 > best.0 { best = (a.2 + b.2, vec![g.bf[a.0].id, g.bf[b.0].id]) } } }
                    }
                    // --- names2 (more than two: the most for each point first)
                    if most > 2 {
                        let mut v: Vec<&(usize, i32, f32)> = all.iter().filter(|a| a.1 <= n).collect();
                        v.sort_by(|a, b| (b.2 / b.1 as f32).total_cmp(&(a.2 / a.1 as f32)).then(a.0.cmp(&b.0)));
                        let (mut sum, mut left, mut of) = (0.0, n, vec![]);
                        for a in v { if a.1 <= left && of.len() < most { left -= a.1; sum += a.2; of.push(g.bf[a.0].id) } }
                        if sum > best.0 { best.1 = of }
                    }
                    best.1
                };
                let ids = self.choose_perms(me, "Damage to which targets?", about, |g| ok(g).into_iter().map(|i| g.bf[i].id).collect(), 0, most.min(n as usize), hint);
                let mut left = n;
                let mut plan = vec![];
                for (k, &id) in ids.iter().enumerate() {
                    let Some(i) = self.idx(id) else { continue };
                    let rest = (ids.len() - k - 1) as i32;
                    let d = if rest == 0 { left } else {
                        let of: Vec<i32> = (1..=left - rest).collect();
                        let want = need(self, i).min(left - rest);
                        let j = self.choose_number(me, "How much damage to the first of them?", about, &of, |_| (want - 1).max(0) as usize);
                        of.get(j).copied().unwrap_or(1)
                    };
                    plan.push((id, d));
                    left -= d;
                }
                for (id, d) in plan { if let Some(i) = self.idx(id).and_then(|i| self.targeted(i, me)) { say!(self, "    {d} damage to {}", self.def(self.bf[i].card).name); self.dmg_perm(i, d, &c.src) } }
            }
            Fx::Comet => {
                let all = c.x;
                // the best targets for so much damage each: who dies of it first, then what, then faces
                let pick = |g: &Game, d: i32, n: usize| -> Vec<Pick> {
                    let mut v: Vec<(f32, u32, Pick)> = g.opps(me).into_iter().filter(|&q| !g.veiled(q)).map(|q| { let l = g.pl[q as usize].life; (if l <= d { 1000.0 } else { 0.0 } + w[q as usize] * 3.0 * ((l.max(0) as f32).sqrt() - ((l - d).max(0) as f32).sqrt()), q as u32, Pick::Player(q)) }).collect();
                    v.extend((0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me) && g.bf[i].kw & INDESTRUCTIBLE == 0 && g.bf[i].t - g.bf[i].dmg <= d).map(|i| (g.riddance(i, me, &w), 100 + g.bf[i].id, Pick::Perm(g.bf[i].id))).filter(|x| x.0 > 0.0));
                    v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                    v.into_iter().take(n).map(|x| x.2).collect()
                };
                let hit = |g: &mut Game, of: &[Pick], d: i32, src: &View| for k in of { match k {
                    Pick::Player(q) => { say!(g, "    {d} damage to {}", g.name(*q)); g.dmg_player(*q, d, src, false) }
                    Pick::Perm(id) => if let Some(i) = g.idx(*id).and_then(|i| g.targeted(i, me)) { say!(g, "    {d} damage to {}", g.def(g.bf[i].card).name); g.dmg_perm(i, d, src) },
                    _ => {}
                } };
                let src = c.src;
                let most = if self.is_human(me) { all.max(0) } else { all.clamp(0, 6) };
                let of: Vec<i32> = (0..=most).collect();
                let k = self.choose_number(me, "How often is it kicked? (each time 1 damage less for each target, and one target more)", about, &of, |g| g.try_each(me, of.len(), |g, k| { let v = pick(g, all - k as i32, k + 1); hit(g, &v, all - k as i32, &src) })) as i32;
                let d = all - k;
                let mut to = pick(self, d, k as usize + 1);
                if self.is_human(me) {
                    let mut every: Vec<Pick> = self.open_players(me, true).into_iter().map(Pick::Player).collect();
                    every.extend((0..self.bf.len()).filter(|&i| self.bf[i].types & (CREATURE | PLANESWALKER) != 0 && self.targetable(i, me)).map(|i| Pick::Perm(self.bf[i].id)));
                    let n = (k as usize + 1).min(every.len());
                    let v = self.choose_some(me, &format!("{d} damage to which {n} targets?"), about, &every, n, n, |_| (0..n).collect());
                    to = v.into_iter().map(|k| every[k].clone()).collect();
                }
                hit(self, &to, d, &src);
            }
            Fx::Acres => if let Some(i) = self.idx(c.it.id) { self.bf[i].acres = true },
            Fx::Bond { it } => {
                let Some(i) = self.idx(c.src.id).filter(|&i| self.bf[i].mate == 0 && self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0) else { return };
                let (id, new) = (self.bf[i].id, c.it.id);
                let of = |g: &Game| (0..g.bf.len()).filter(|&j| { let m = &g.bf[j]; m.id != id && m.ctrl == me && m.mate == 0 && m.types & CREATURE != 0 && (!*it || m.id == new) }).collect::<Vec<_>>();
                let all: Vec<u32> = of(self).into_iter().map(|j| self.bf[j].id).collect();
                if all.is_empty() { return }
                // (the best creature that can use it; a small one that has just come may wait for something better)
                let go = |g: &mut Game, k: usize| if let Some(&x) = all.get(k) { let (i, j) = (g.idx(id).unwrap(), g.idx(x).unwrap()); (g.bf[i].mate, g.bf[j].mate) = (x, id); g.refresh() };
                let show = |_: &Game, k: usize| or_none(all.get(k).map(|&x| Pick::Perm(x)));
                let k = self.ask_by(me, "Pair it with which creature?", about, all.len() + 1, show, |g| (0..all.len()).max_by(|&a, &b| { let v = |x: u32| { let i = g.idx(x).unwrap(); g.perm_value(i) + if g.can_attack(&g.bf[i]) { 1.0 } else { 0.0 } }; v(all[a]).total_cmp(&v(all[b])) }).unwrap());
                if let Some(&x) = all.get(k) { say!(self, "    {} is paired with {}", self.def(c.src.card).name, self.def(self.bf[self.idx(x).unwrap()].card).name) }
                go(self, k);
            }
            Fx::Blitzed { to } => for id in self.sel_perms(None, to, c) { if let Some(i) = self.idx(id) { (self.bf[i].until, self.bf[i].blitzed) = (Some(How::Sacrifice), true) } },
            Fx::Guarded { name } => {
                let card = self.pop_top(me);
                let id = self.enter(self.db.index[name], me, me, 0, false, false, None);
                let Some(card) = card else { return };
                say!(self, "    {} exiles a card face down", self.name(me));
                self.pl[me as usize].gone.push(card);
                self.named.guarded.push((id, card, me));
            }
            _ => {}
        }
    }
    /// Ward: several permanents are sacrificed, or what aims at it is countered.
    pub(super) fn pays_ward_sacs(&mut self, card: CardId, by: u8, f: &'static Filter, n: usize) -> bool {
        let of = self.victims(by, f);
        let name = &self.def(card).name;
        if of.len() < n { say!(self, "    {} can't pay for the ward of {name}", self.name(by)); return false }
        let few = of[..n].to_vec();
        if !self.choose_may(by, &format!("Ward of {name}: sacrifice {n} permanents?"), Some(card), |_| true) { return false }
        let ids = self.choose_perms(by, "Sacrifice which #?", Some(card), |_| of.clone(), n, n, |_| few);
        self.go_together(&ids, How::Sacrifice, true);
        true
    }
    /// The upkeep of a player whose attack would be the end of somebody: nobody attacks this turn (Orim's Chant, kicked).
    pub(super) fn chant_upkeep(&mut self, p: u8) {
        if self.depth > 0 || self.over || !self.pl[p as usize].alive { return }
        for q in self.opps(p) {
            if self.is_human(q) { continue }
            let h = &self.pl[q as usize].hand;
            let Some(a) = (0..h.len()).filter(|&k| matches!(self.def(h[k]).r.spell.first(), Some(Fx::Chant))).map(|k| Action::Cast(From::Hand(k), 1)).find(|&a| self.legal(q, a)) else { continue };
            if self.onslaught(p, q, &[]).0 < self.pl[q as usize].life { continue }
            say!(self, " {} in the upkeep:", self.name(q));
            self.act(q, a);
            return;
        }
    }
    // ---- copies
    /// How many copies more each effect of p's makes.
    pub(super) fn copies_more(&self, p: u8) -> i32 { self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.more_copies).count() as i32 }
    /// One effect copies this spell n times (and once more for each Twinning Staff). The copy of a permanent spell is a token.
    pub(super) fn spell_copies(&mut self, p: u8, card: CardId, x: i32, n: i32) {
        if n <= 0 { return }
        let n = n + if self.any.named { self.copies_more(p) } else { 0 };
        let was = std::mem::replace(&mut self.named.several, true);
        for _ in 0..n {
            if self.def(card).types & PERMANENT == 0 { self.copy_spell(p, card, x); continue }
            if self.bf.iter().filter(|m| m.ctrl == p).count() >= 150 { break }
            let v = self.card_view(card, p);
            let mut c = Ctx { it: v, n: x, ..self.ctx(p, v) };
            self.apply(&COPY, &mut c);
            self.refresh();
        }
        self.named.several = was;
    }
    /// p has activated an ability (it is paid for): the copies of it resolve first, each with targets of its own.
    pub(super) fn act_copies(&mut self, p: u8, v: View, ab: &'static Act, c: &Ctx) {
        let mana = ab.loyalty.is_none() && ab.fx.iter().any(|f| matches!(f, Fx::AddMana { .. } | Fx::AddAny { .. } | Fx::AddMix { .. } | Fx::AddOf { .. } | Fx::AddFor { .. }));
        if mana || self.copying || matches!(ab.fx.first(), Some(Fx::CopyTrigger | Fx::CopySpell { .. } | Fx::Counter { .. } | Fx::CopyCast)) || ab.fx.is_empty() { return }
        let by: Vec<(u32, Option<Cost>, Option<u8>)> = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| {
            let r = &self.def(m.card).r;
            // --- names3
            if r.flourish { return (ab.cost.x > 0).then_some((m.id, None, None)) }
            if let Some((f, k)) = &r.echo_acts { return self.fits(f, &v, p, m.id).then_some((m.id, *k, None)) }
            if !r.copies_acts || m.id == v.id || r.copy_src.as_ref().is_some_and(|f| !self.fits(f, &v, p, m.id)) { return None }
            r.act.iter().position(|a| matches!(a.fx.first(), Some(Fx::CopyTrigger))).map(|k| (m.id, None, Some(k as u8)))
        }).collect();
        for (id, cost, act) in by {
            let Some(i) = self.idx(id) else { continue };
            let about = self.bf[i].card;
            // --- named3 (Gogo: X times)
            let times = match act { Some(k) if self.bf[i].tapped || self.def(self.bf[i].card).r.act[k as usize].cost.x == 0 => 1, Some(k) => self.copies_paid(p, id, k), None => 1 };
            if times == 0 { continue }
            let way = act.map(|k| Action::Ability(id, k, if self.def(self.bf[i].card).r.act[k as usize].cost.x > 0 { times } else { 0 }));
            if cost.is_some_and(|k| !self.can_pay(p, &k, None, 0)) || way.is_some_and(|a| !self.legal(p, a)) { continue }
            let pay = |g: &mut Game| { if let Some(k) = cost { g.pay(p, &k, None, 0); } if let Some(a) = way { g.copying = true; g.act(p, a); g.copying = false } };
            let base = Game::again(c);
            let go = |g: &mut Game| for _ in 0..times { let mut x = Game::again(&base); g.aims_anew(); g.run(&ab.fx, &mut x); g.settle(); if g.over { return } };
            if cost.is_some() || way.is_some() {
                let title = self.titled(p, || format!("Copy the ability of {}?", self.def(v.card).name));
                if self.ask_each(p, &title, Some(about), 2, |_, k| yes_no(k), |g, k| if k == 0 { pay(g); go(g) }) != 0 { continue }
                pay(self);
            }
            say!(self, "    {} copies the ability of {}", self.def(about).name, self.def(v.card).name);
            go(self);
            if self.over || !self.pl[p as usize].alive { return }
        }
        self.aims_anew();
    }
    /// An opponent's permanent counters the first spell of its kind each turn. (Its trigger is used up by a spell that can't be countered, too.)
    pub(super) fn foiled_first(&mut self, p: u8, card: CardId, x: i32) -> bool {
        let v = self.spell_view(card, p, x, false);
        let Some(i) = (0..self.bf.len()).find(|&i| { let m = &self.bf[i]; m.ctrl != p && !m.blank && !m.foiled && self.def(m.card).r.foils.as_ref().is_some_and(|f| self.fits(f, &v, m.ctrl, m.id)) }) else { return false };
        self.bf[i].foiled = true;
        say!(self, "    {} counters {}", self.def(self.bf[i].card).name, self.def(card).name);
        (self.countered_by, self.rebuffed, self.delayed) = (Some((self.bf[i].ctrl, false)), false, 0);
        true
    }
    /// A creature that was cast for its blitz cost has died: a card.
    pub(super) fn blitz_dies(&mut self, it: &View) {
        // (it is still there as this is emitted, or just gone: `leaving` knows it)
        if self.named.blitzed.contains(&it.id) { self.named.draws.push(it.ctrl) }
    }
    // ---- counters
    /// n counters were put on the permanent at i (by whom, if that is known: else by who controls the effect).
    pub(super) fn puts(&mut self, i: usize, n: i32, by: Option<u8>) {
        if n <= 0 { return }
        let v = self.view(i);
        let by = by.unwrap_or_else(|| self.putter(v.ctrl));
        self.emit_n(Ev::Puts, v, by, n);
    }
    pub(super) fn puts_on(&mut self, q: u8, n: i32) {
        if n <= 0 { return }
        // (poison from damage in combat: by whoever attacks)
        let by = self.now.map_or(if self.phase == Phase::Combat { self.active } else { q }, |x| x.4.ctrl);
        let v = self.plain_view(self.deck(q).commander, q);
        self.emit_n(Ev::Puts, v, by, n);
    }
    // ---- what an opponent does
    /// The spell on top of the stack has a creature of `me`'s, or `me`, as its only target.
    pub(super) fn aimed_at_beast(&self, me: u8) -> bool {
        if self.stack.last().is_none_or(|s| s.ctrl == me) { return false }
        let Some((t, _)) = self.other_targets(me) else { return false };
        if t & PLAYER != 0 { return t & !PLAYER == me as u32 }
        self.idx(t).is_some_and(|i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0)
    }
    /// The answer that q would use takes the spell over: what the spell does for q then.
    pub(crate) fn commandeer_gain(&self, q: u8, p: u8, card: CardId, x: i32, w: &[f32; 4]) -> f32 {
        if self.depth > 0 { return 0.0 }
        let v = self.spell_view(card, p, x, false);
        if !self.counterspell(q, p, &v).is_some_and(|k| self.def(self.pl[q as usize].hand[k]).r.commandeers) { return 0.0 }
        let mut g = self.probe();
        g.resolve_spell_inner(q, card, x, false);
        g.settle();
        (g.score(q, w) - self.score(q, w)).max(0.0)
    }
    /// Who exiles a card that would go to q's graveyard, and with what (Valgavoth). `held`: who controlled it.
    pub(super) fn devourer(&self, q: u8, held: u8) -> Option<(u8, u32)> {
        self.bf.iter().find(|m| m.ctrl != q && m.ctrl != held && !m.blank && self.def(m.card).r.devours).map(|m| (m.ctrl, m.id))
    }
    pub(super) fn devour_card(&mut self, p: u8, id: u32, q: u8, card: CardId) {
        let l = &mut self.pl[q as usize];
        if let Some(k) = l.gone.iter().rposition(|&c| c == card) { l.gone.remove(k); }
        self.pl[p as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: true, owner: q, any: false, by: HOARD | id & (HOARD - 1) });
    }
    // ---- combat
    pub(crate) fn sheathed(&self, m: &Perm) -> bool { m.attached != 0 && !m.blank && self.def(m.card).r.sheathed }
    /// First strike for what fights somebody that Sting is for. (Until the next `refresh`: long enough for the first of the two steps.)
    pub(super) fn stings(&mut self, blocks: &[(u32, u8, Vec<u32>)]) {
        for k in 0..self.bf.len() {
            let (on, p, id) = (self.bf[k].attached, self.bf[k].ctrl, self.bf[k].id);
            let Some(f) = self.def(self.bf[k].card).r.stings.as_ref().filter(|_| on != 0 && !self.bf[k].blank) else { continue };
            let foe = |g: &Game, x: u32| g.idx(x).is_some_and(|i| g.fits_at(f, i, p, id));
            if blocks.iter().any(|(a, _, b)| *a == on && b.iter().any(|&x| foe(self, x)) || b.contains(&on) && foe(self, *a)) { if let Some(i) = self.idx(on) { self.bf[i].kw |= FIRST } }
        }
    }
    /// How many attackers more this one can block.
    fn more_blocks(&self, i: usize) -> usize {
        self.bf.iter().filter(|m| !m.blank && self.def(m.card).r.blocks_more.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id))).count()
    }
    /// The damage that the blocker at j deals to attacker `a` when it blocks several: enough for each in turn, the rest to the last.
    pub(super) fn shared_blow(&self, blocks: &[(u32, u8, Vec<u32>)], a: u32, j: usize, n: i32, dealt: &[(u32, i32, View)]) -> i32 {
        let id = self.bf[j].id;
        let gone: i32 = dealt.iter().filter(|x| x.2.id == id).map(|x| x.1).sum();
        let left = (n - gone).max(0);
        let last = blocks.iter().filter(|b| b.2.contains(&id) && self.idx(b.0).is_some_and(|i| self.bf[i].attacking.is_some())).last().is_none_or(|b| b.0 == a);
        if last { return left }
        let need = self.idx(a).map_or(0, |i| if self.bf[j].kw & DEATHTOUCH != 0 { 1 } else { (self.bf[i].t - self.bf[i].dmg).max(0) });
        left.min(need)
    }
    /// Creatures of q's that can block one attacker more do so where it helps.
    pub(super) fn blocks_again(&mut self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        if self.over || self.one_fighter() { return }
        for j in 0..self.bf.len() {
            if self.bf[j].ctrl != q || self.bf[j].types & CREATURE == 0 { continue }
            let id = self.bf[j].id;
            for _ in 0..self.more_blocks(j).min(4) {
                if !blocks.iter().any(|b| b.2.contains(&id)) { break }
                let of: Vec<usize> = (0..blocks.len()).filter(|&k| blocks[k].1 == q && !blocks[k].2.contains(&id) && self.idx(blocks[k].0).is_some_and(|a| { let a = &self.bf[a]; self.may_block(&self.bf[j], a) && !(a.kw & ONE_BLOCKER != 0 && !blocks[k].2.is_empty()) && !(a.kw & (MENACE | THREE_BLOCKERS) != 0 && blocks[k].2.is_empty()) })).collect();
                if of.is_empty() { break }
                let best = |g: &Game| {
                    // (an attacker that nobody blocks, if this one lives through both or the damage hurts; else none)
                    let m = &g.bf[g.idx(id).unwrap()];
                    let taken: i32 = blocks.iter().filter(|b| b.2.contains(&id)).filter_map(|b| g.idx(b.0)).map(|a| g.bf[a].p.max(0)).sum();
                    of.iter().enumerate().filter(|(_, &k)| blocks[k].2.is_empty()).map(|(n, &k)| (n, &g.bf[g.idx(blocks[k].0).unwrap()]))
                        .filter(|(_, a)| a.kw & DEATHTOUCH == 0 && taken + a.p < m.t - m.dmg || a.p * 4 >= g.pl[q as usize].life).max_by_key(|(_, a)| a.p).map_or(of.len(), |x| x.0)
                };
                let k = self.ask_by(q, "It can block another attacker. Which one?", Some(self.bf[j].card), of.len() + 1, |_, k| or_none(of.get(k).map(|&k| Pick::Perm(blocks[k].0))), best);
                let Some(&k) = of.get(k) else { break };
                blocks[k].2.push(id);
            }
        }
    }
    // ---- costs
    /// How many cards from hand are exiled for a March: as few as will do.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn marchers(&self, p: u8, card: CardId, from: From, f: &Filter, n: i32, cost: &Cost, v: &View) -> i32 {
        let have = self.pl[p as usize].hand.iter().enumerate().filter(|&(i, &h)| from != From::Hand(i) && self.fits(f, &self.card_view(h, p), p, 0)).count() as i32;
        let _ = card;
        let most = have.min((cost.g as i32 + n - 1) / n);
        (0..=most).find(|k| self.can_pay(p, &Cost { g: (cost.g as i32 - k * n).max(0) as u8, ..*cost }, Some(v), 0)).unwrap_or(0)
    }
    pub(super) fn march_away(&mut self, p: u8, card: CardId, f: &Filter, n: i32) {
        for _ in 0..n.max(0) {
            let of: Vec<usize> = (0..self.pl[p as usize].hand.len()).filter(|&k| self.fits(f, &self.card_view(self.pl[p as usize].hand[k], p), p, 0)).collect();
            if of.is_empty() { return }
            let k = self.ask_by(p, "Exile which card from your hand?", Some(card), of.len(), |g, k| Pick::Hand(g.pl[p as usize].hand[of[k]]), |g| (0..of.len()).min_by(|&a, &b| g.want(p, g.pl[p as usize].hand[of[a]]).total_cmp(&g.want(p, g.pl[p as usize].hand[of[b]]))).unwrap());
            let gone = self.pl[p as usize].hand.remove(of[k]);
            say!(self, "    exiles {} from hand", self.def(gone).name);
            self.pl[p as usize].gone.push(gone);
        }
    }
    pub(super) fn less_hues(&self, p: u8, v: &View, cost: &mut Cost) {
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            let Some((f, hues)) = &self.def(m.card).r.less_hues else { continue };
            if !self.fits(f, v, p, m.id) { continue }
            let mut free = 0u8;
            for h in hues.chars() { if let Some(k) = COLORS.iter().position(|&c| c == h) { if cost.c[k] > 0 { cost.c[k] -= 1 } else { free |= 1 << k } } }
            // (a hybrid symbol counts as one of its colours)
            let n = (cost.h.0 & free).count_ones().min(cost.h.1 as u32) as u8;
            cost.h.1 -= n;
            if cost.h.1 == 0 { cost.h.0 = 0 }
        }
    }
    /// A cost of several kinds of hybrid mana: the first way to pay it that works.
    pub(super) fn hybrids(&self, p: u8, kinds: &str, cost: Cost, v: &View) -> Cost {
        let of: Vec<Vec<usize>> = kinds.split_whitespace().map(|k| k.chars().filter_map(|c| COLORS.iter().position(|&x| x == c)).collect()).collect();
        let n: usize = of.iter().map(|k| k.len()).product();
        let base = Cost { c: [cost.c[0], cost.c[1], cost.c[2], cost.c[3], cost.c[4] - of.len().min(cost.c[4] as usize) as u8], ..cost };
        let way = |mut k: usize| { let mut c = base; for o in &of { c.c[o[k % o.len()]] += 1; k /= o.len() } c };
        (0..n).map(way).find(|c| self.can_pay(p, c, Some(v), 0)).unwrap_or(way(0))
    }
    /// For a spell that p's Defilers are for: with as little life as will do. None: no such rule.
    pub(super) fn plan_defiled(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32, best: bool) -> Option<Option<Paid>> {
        let v = spell.filter(|v| v.id == 0)?;
        let of: Vec<usize> = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.defiles.as_ref().filter(|(f, _)| self.fits(f, v, p, m.id)).and_then(|(_, c)| COLORS.iter().position(|x| x == c))).collect();
        if of.is_empty() { return None }
        if let Some(r) = self.plan_mana(p, cost, spell, skip, best) { return Some(Some(r)) }
        let q = &self.pl[p as usize];
        if q.fixed.is_some() || q.aegis.is_some() || self.named.no_loss { return Some(None) }
        let mut k = *cost;
        for (n, c) in of.into_iter().enumerate() {
            let l = 2 * (n as i32 + 1);
            if q.life <= l { break }
            if k.c[c] > 0 { k.c[c] -= 1 } else if k.h.1 > 0 && k.h.0 >> c & 1 == 1 { k.h.1 -= 1; if k.h.1 == 0 { k.h.0 = 0 } }
            if let Some(mut r) = self.plan_mana(p, &k, spell, skip, true) { r.life += l; return Some((r.life < q.life).then_some(r)) }
        }
        Some(None)
    }
    // ---- winning and losing
    /// Something says that p can't win the game: a rule of its own (Abyssal Persecutor), or an opponent's (Platinum Angel).
    pub(super) fn cant_win(&self, p: u8) -> bool {
        self.any.gifts && self.has(p, |r| r.mercy) || self.opps(p).into_iter().any(|q| self.has(q, |r| r.cant_lose))
    }
    /// The world rule (704.5k): only the newest one stays.
    pub(super) fn one_world(&mut self) {
        let of: Vec<u32> = self.bf.iter().filter(|m| self.def(m.card).world).map(|m| m.id).collect();
        let Some(&new) = of.iter().max() else { return };
        for id in of.into_iter().filter(|&id| id != new) { if let Some(i) = self.idx(id) { say!(self, "    {} goes: there is a newer world", self.def(self.bf[i].card).name); self.leave(i, How::Destroy) } }
    }
    /// It exiles itself and comes back (Nezahal): for the pilot a way out of harm.
    pub(crate) fn steps_out(a: &Act) -> bool {
        matches!(&a.fx[..], [Fx::Remove { how: How::Exile, to: Sel::Src }, Fx::Later { fx, .. }] if matches!(&fx[..], [Fx::Move { card: Some(Sel::Src), to: Goal::Battlefield, .. }]))
    }
    // ---- lands
    /// A land of this type is a Mountain and nothing else (Blood Moon).
    pub(super) fn reddened(&self, i: usize, types: u8) -> bool {
        let v = View { types, ..self.view(i) };
        self.bf.iter().any(|m| { let r = &self.def(m.card).r; r.reddens.as_ref().or(r.soaks.as_ref()).is_some_and(|f| self.fits(f, &v, m.ctrl, m.id)) })
    }
    pub(super) fn reddens(&self, p: u8, card: CardId) -> bool {
        let v = self.card_view(card, p);
        self.bf.iter().any(|m| { let r = &self.def(m.card).r; r.reddens.as_ref().or(r.soaks.as_ref()).is_some_and(|f| self.fits(f, &v, m.ctrl, m.id)) })
    }
    /// Tokens that guarded a card have left (Ugin, the Ineffable): it goes to hand. And cards for creatures that died after a blitz.
    pub(super) fn guards_gone(&mut self) {
        self.named.blitzed = self.bf.iter().filter(|m| m.blitzed).map(|m| m.id).collect();
        for q in std::mem::take(&mut self.named.draws) { if self.pl[q as usize].alive { self.draw(q, 1) } }
        if self.named.guarded.is_empty() { return }
        let all = std::mem::take(&mut self.named.guarded);
        for (id, card, p) in all {
            if self.idx(id).is_some() || self.phased.iter().any(|x| x.perms.iter().any(|m| m.id == id)) { self.named.guarded.push((id, card, p)); continue }
            let q = &mut self.pl[p as usize];
            let Some(k) = q.gone.iter().rposition(|&x| x == card) else { continue };
            q.gone.remove(k);
            q.hand.push(card);
            say!(self, "    the card that {} guarded goes to hand", self.name(p));
        }
    }
    /// Looks at the top n cards of p's library and puts any of them on the bottom.
    pub(super) fn scry(&mut self, me: u8, n: i32, about: CardId) {
        let mut seen: Vec<CardId> = (0..n).filter_map(|_| self.pop_top(me)).collect();
        let mut keep = vec![];
        if self.is_human(me) {
            let (go, stay) = self.sift(me, "Put which of the top cards on the bottom of your library?", Some(about), seen.clone(), |g| (0..seen.len()).filter(|&k| !g.wants_on_top(me, seen[k])).collect());
            self.to_bottom(me, go);
            (seen, keep) = (vec![], stay.into_iter().rev().collect());
        }
        while let Some(k) = seen.pop() {
            if self.wants_on_top(me, k) { keep.push(k) } else { self.to_bottom(me, vec![k]) }
        }
        self.pl[me as usize].library.extend(keep);
        // --- late
        if n > 0 { self.tell_of(Ev::Scried, me, n) }
    }
    fn scorch(&mut self, me: u8, n: i32, c: &Ctx) {
        say!(self, "    {n} damage to each opponent");
        for q in self.opps(me) { self.dmg_player(q, n, &c.src, false) }
    }
}

#[cfg(test)]
impl Game {
    /// What this land or stone can make mana of.
    pub fn hues_from(&self, p: u8, id: u32) -> Option<u8> { self.sources(p, None, 0).iter().find(|s| self.bf[s.i].id == id).map(|s| s.mask) }
    pub fn mill_now(&mut self, p: u8, n: i32) { self.mill(p, n); self.settle() }
    pub fn shows_top(&self, p: u8) -> bool { self.sees_top(p) }
    pub fn rampaging(&mut self) { self.rampage() }
    pub fn proliferate_now(&mut self, p: u8) { let mut c = self.ctx(p, self.plain_view(self.deck(p).commander, p)); self.apply(&Fx::Proliferate, &mut c); self.settle() }
}
