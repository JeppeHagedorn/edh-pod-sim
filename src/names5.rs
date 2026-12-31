//! Cards by name, the fifth round, its second half: cards that are played from under a permanent, spells that change on the way, tokens that become others. What it remembers is `Fifth`
//! (src/named5.rs); the entries are in data/cards/common.json, the tests in src/tests/named5.rs. A child module of game.rs.
use super::*;
use crate::db::KeptPlay;
use crate::human::{or_none, Pick};
use crate::say;

/// (`Playable::by`) exiled with this permanent, which says when it may be played (`Rules::kept_play`)
const CLASSED: u32 = 3 << 25;
const CLASSES: u32 = (1 << 25) - 1;
pub(super) fn classed_by(by: u32) -> Option<u32> { (by & !CLASSES == CLASSED).then_some(by & CLASSES) }

impl Game {
    /// For the pilot: what this card is worth on the battlefield.
    fn body_worth(&self, k: CardId) -> f32 { let d = self.def(k); d.engine + if d.types & CREATURE != 0 { d.p as f32 + 0.5 * d.t as f32 } else { 0.0 } }

    // ---- cards exiled with a permanent
    fn class_rule(&self, p: u8, id: u32) -> Option<&'static KeptPlay> {
        let m = &self.bf[self.idx(id)?];
        let r = self.def(m.card).r.kept_play.as_ref().filter(|_| m.ctrl == p && !m.blank)?;
        (!r.mine || self.active == p).then_some(())?;
        self.holds_for(m, &r.cond).then_some(r)
    }
    pub(super) fn class_open(&self, p: u8, e: &Playable) -> bool {
        let Some(r) = classed_by(e.by).and_then(|id| self.class_rule(p, id)) else { return false };
        (if self.def(e.card).types & LAND != 0 { r.lands } else { r.f.as_ref().is_none_or(|f| self.fits(f, &self.card_view(e.card, e.owner), p, 0)) }) && (r.counters == 0 || self.counters_among(p) >= r.counters)
    }
    fn counters_among(&self, p: u8) -> i32 { self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).map(|m| self.kinds_on(m).iter().map(|k| k.1).sum::<i32>()).sum() }
    /// The card at i in p's exile is cast: what that costs besides.
    pub(super) fn class_taken(&mut self, p: u8, i: usize) {
        let (card, by) = { let e = &self.pl[p as usize].exile[i]; (e.card, e.by) };
        let Some(r) = classed_by(by).and_then(|id| self.class_rule(p, id)) else { return };
        if r.finality { self.named.fifth.finals = Some(card) }
        for _ in 0..r.counters {
            // (what is bad for its creature goes first, then what is missed least)
            let of: Vec<(u32, crate::db::Counted)> = self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).flat_map(|m| self.kinds_on(m).into_iter().map(move |k| (m.id, k.0))).collect();
            let cost = |g: &Game, x: &(u32, crate::db::Counted)| { let i = g.idx(x.0).unwrap(); if matches!(x.1.0, "-1/-1" | "stun" | "finality") { -1.0 } else { 1.0 + 0.1 * g.perm_value(i).max(0.0) } };
            let k = self.ask_by(p, "Remove which counter?", Some(card), of.len(), |g, k| Pick::Text(format!("{} from {}", of[k].1.0, g.def(g.bf[g.idx(of[k].0).unwrap()].card).name)),
                |g| (0..of.len()).min_by(|&a, &b| cost(g, &of[a]).total_cmp(&cost(g, &of[b]))).unwrap_or(0));
            let Some(&(id, kind)) = of.get(k) else { break };
            let i = self.idx(id).unwrap();
            self.take_kind(i, kind, 1);
        }
        self.refresh();
    }
    /// The card, already out of its zone, is exiled with this permanent.
    fn exile_under(&mut self, me: u8, id: u32, card: CardId, owner: u8) {
        let r = self.idx(id).and_then(|i| self.def(self.bf[i].card).r.kept_play.as_ref());
        match r {
            Some(r) if !(r.own && owner != me) => self.pl[me as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner, any: r.any, by: CLASSED | id & CLASSES }),
            _ => self.pl[owner as usize].gone.push(card),
        }
    }
    /// For the pilot: cards that can be played from there, spells that come back at the end of the turn, and a copy that is still to come.
    pub(crate) fn fifth_value(&self, p: u8) -> f32 {
        let f = &self.named.fifth;
        let mut v = 0.0;
        if self.pl[p as usize].exile.iter().any(|e| classed_by(e.by).is_some()) {
            v += self.pl[p as usize].exile.iter().filter(|e| self.class_open(p, e)).map(|e| 0.4 + 0.15 * self.card_worth(e.card)).sum::<f32>().min(6.0);
        }
        v += f.feathers.iter().filter(|x| x.0 == p).map(|x| 0.8 * self.card_worth(x.1)).sum::<f32>();
        // (a creature in hand that would enter as something better)
        if let Some((o, None)) = &f.mirrored {
            let new = self.body_worth(o.card);
            let q = &self.pl[p as usize];
            if self.active == p { v += q.hand.iter().enumerate().filter(|&(k, &c)| self.def(c).types & CREATURE != 0 && self.legal(p, Action::Cast(From::Hand(k), 0))).map(|(_, &c)| 0.7 * (new - self.body_worth(c))).fold(0.0, f32::max) }
        }
        v
    }
    /// What this permanent becomes as it enters, if Mystic Reflection waits for it. (All that enter at once.)
    pub(super) fn enters_mirrored(&mut self, m: &mut Perm) -> bool {
        let Some((_, when)) = &self.named.fifth.mirrored else { return false };
        if m.types & (CREATURE | PLANESWALKER) == 0 || is_battle(m.types) { return false }
        if when.is_some_and(|w| w != self.named.wave) { self.named.fifth.mirrored = None; return false }
        let wave = self.named.wave;
        let x = self.named.fifth.mirrored.as_mut().unwrap();
        x.1 = Some(wave);
        let o = x.0.clone();
        let was = m.card;
        let d = self.def(o.card);
        (m.orig, m.card, m.stays, m.common, m.imprint, m.shields, m.also) = (Some(m.orig.unwrap_or(was)), o.card, true, o.common, o.imprint, d.r.shields, o.also);
        m.shapes = o.shapes.iter().filter(|s| s.copied).cloned().collect();
        m.types = d.types | m.shapes.iter().fold(0, |a, s| a | s.types);
        m.tapped |= d.r.tapped;
        say!(self, "    {} enters as a copy of {}", self.def(was).name, d.name);
        true
    }
    /// It was cast from under a permanent that says so: it enters with a finality counter.
    pub(super) fn final_card(&mut self, card: CardId) -> bool { if self.named.fifth.finals == Some(card) { self.named.fifth.finals = None; true } else { false } }

    // ---- the first tokens of a turn
    /// p is about to create this token: is it a copy of a creature instead (Esix, Mirrormind Crown)? Asked once for all that one effect creates, for the first ones of a turn.
    pub(super) fn token_instead(&mut self, card: CardId, p: u8) -> Option<u32> {
        if self.named.fifth.twinning_now { return None }
        if let Some((q, t)) = self.named.fifth.twinning { if q == p { return t.filter(|&t| self.idx(t).is_some()) } }
        let bit = 1 << (p & 7);
        let first = self.named.fifth.created & bit == 0;
        self.named.fifth.created |= bit;
        self.named.fifth.twinning = Some((p, None));
        if !first { return None }
        let mut of: Vec<u32> = vec![];
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            let r = &self.def(m.card).r;
            if r.first_twin && self.active == p { of.extend(self.bf.iter().filter(|o| o.id != m.id && o.types & CREATURE != 0).map(|o| o.id)) }
            if r.first_worn && self.idx(m.attached).is_some_and(|i| self.bf[i].types & CREATURE != 0) { of.push(m.attached) }
        }
        of.sort();
        of.dedup();
        if of.is_empty() { return None }
        let own = |g: &Game| g.body_worth(card);
        // (a second one of its own that is legendary is lost at once)
        let worth = |g: &Game, x: u32| { let m = &g.bf[g.idx(x).unwrap()]; if g.view(g.idx(x).unwrap()).legendary && g.bf.iter().any(|o| o.ctrl == p && o.card == m.card) { -1.0 } else { g.body_worth(m.card) } };
        let k = self.ask_by(p, "Create copies of which creature instead?", Some(card), of.len() + 1, |_, k| or_none(of.get(k).map(|&x| Pick::Perm(x))), |g| {
            let best = (0..of.len()).max_by(|&a, &b| worth(g, of[a]).total_cmp(&worth(g, of[b]))).unwrap();
            if worth(g, of[best]) > own(g) { best } else { of.len() }
        });
        let t = of.get(k).copied();
        self.named.fifth.twinning = Some((p, t));
        t
    }

    // ---- attacks
    /// The attack of p's goes the way that Teyo has said.
    pub(super) fn wrong_way(&self, p: u8, q: u8) -> bool {
        let Some((left, _)) = self.named.fifth.heading else { return false };
        let n = self.pl.len() as u8;
        (1..n).map(|k| if left { (p + k) % n } else { (p + n - k) % n }).find(|&x| self.pl[x as usize].alive) != Some(q)
    }
    /// If one creature of p's attacks, all do (War's Toll).
    pub(super) fn dragged(&self, mut a: Vec<(u32, u8)>) -> Vec<(u32, u8)> {
        let p = self.active;
        if a.is_empty() || self.one_fighter() || !self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.tolls) { return a }
        let first = a[0].1;
        for m in self.bf.iter().filter(|m| m.ctrl == p && self.can_attack(m)) {
            if a.iter().any(|x| x.0 == m.id) { continue }
            let of: Vec<u8> = self.opps(p).into_iter().filter(|&q| self.heads_for(m, q) && self.attack_tax(q) == 0).collect();
            if let Some(&q) = of.iter().find(|&&q| q == first).or(of.first()) { a.push((m.id, q)) }
        }
        a
    }
    /// p has tapped a land for mana: under War's Toll the others follow, once what it is for is paid.
    pub(super) fn toll_lands(&mut self, p: u8) {
        if !self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.tolls) { return }
        for i in 0..self.bf.len() { if self.bf[i].ctrl == p && self.bf[i].types & LAND != 0 { self.bf[i].tapped = true } }
    }

    // ---- spells on their way
    /// p pays so that its spell can't be countered (Vexing Shusher).
    pub(super) fn shushes(&mut self, p: u8) -> bool {
        let Some((id, k)) = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).find_map(|m| self.def(m.card).r.shushes.map(|k| (m.id, k))).filter(|x| self.can_pay(p, &x.1, None, x.0)) else { return false };
        let card = self.bf[self.idx(id).unwrap()].card;
        if !self.choose_may(p, "Pay so that your spell can't be countered?", Some(card), |_| true) { return false }
        say!(self, "    {}: the spell can't be countered", self.def(card).name);
        self.pay(p, &k, None, id);
        true
    }
    /// The spell that Subtlety has caught goes into its owner's library.
    pub(super) fn relegated(&mut self, card: CardId, owner: u8) {
        self.snatched = None;
        if self.deck(owner).leads(card) { return self.go_home(owner, card) }
        let low = self.ask_by(owner, "Your spell goes to the top or the bottom of your library:", Some(card), 2, |_, k| Pick::Text(["Top", "Bottom"][k].into()), |g| (g.card_worth(card) < 1.0) as usize) == 1;
        say!(self, "    {} goes to the {} of its owner's library", self.def(card).name, if low { "bottom" } else { "top" });
        let o = &mut self.pl[owner as usize];
        if low { o.library.insert(0, card) } else { o.library.push(card); o.known_top = true }
    }
    /// An instant or sorcery of p's has resolved and would go to its owner's graveyard: does it stay in exile instead?
    pub(super) fn after_it(&mut self, p: u8, card: CardId, owner: u8, from_hand: bool) -> bool {
        self.named.fifth.deadly = None;
        if let Some(k) = self.named.fifth.plumes.iter().position(|x| *x == (p, card)) {
            self.named.fifth.plumes.retain(|x| *x != (p, card));
            let _ = k;
            say!(self, "    {} is exiled until the end step", self.def(card).name);
            self.pl[owner as usize].gone.push(card);
            self.named.fifth.feathers.push((owner, card));
            return true
        }
        if from_hand {
            if let Some(i) = self.bf.iter().position(|m| !m.blank && self.def(m.card).r.annals) {
                say!(self, "    {} is exiled with {}", self.def(card).name, self.def(self.bf[i].card).name);
                self.bf[i].kept.push((card, owner));
                return true
            }
        }
        false
    }
    /// The end step begins: what waited in exile comes back to hand.
    pub(super) fn feathers_fall(&mut self) {
        for (q, card) in std::mem::take(&mut self.named.fifth.feathers) {
            let o = &mut self.pl[q as usize];
            if let Some(k) = o.gone.iter().rposition(|&x| x == card) { o.gone.remove(k); o.hand.push(card); say!(self, "    {} comes back to hand", self.def(card).name) }
        }
    }
    /// p has cast this creature from a graveyard that Havengul Lich opened: the Lich has its abilities.
    pub(super) fn lich_learns(&mut self, v: &View) {
        let Some(k) = self.named.fifth.havens.iter().position(|x| x.1 == v.card) else { return };
        let (id, card) = self.named.fifth.havens.remove(k);
        if self.idx(id).is_some() && self.def(card).r.act.iter().any(|a| a.zone == Zone::Battlefield) { say!(self, "    it has the abilities of {} this turn", self.def(card).name); self.named.fifth.skills.push((id, card)) }
    }
    /// p has discarded this card.
    pub(super) fn toss_noted(&mut self, p: u8, card: CardId) { let w = self.named.wave; self.named.fifth.tossed.push((p, card, w)) }
    /// The first equip ability of p's this turn costs nothing.
    pub(super) fn equips_for_story(&self, p: u8) -> bool {
        self.named.equips[p as usize & 7] == 0 && self.pl[p as usize].story && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.first_equip)
    }

    // ---- offering
    /// The permanent that is sacrificed as this spell is cast by offering, the one that is missed least of those with which it can be paid.
    pub(crate) fn offered(&self, p: u8, card: CardId) -> Option<u32> {
        let d = self.def(card);
        let k = d.r.other.as_ref()?;
        let all = self.victims(p, k.sac.as_ref()?);
        let v = self.card_view(card, p);
        let fine: Vec<u32> = all.iter().copied().filter(|&id| self.can_pay(p, &self.offering(k.cost, id), Some(&v), id)).collect();
        let worth = |x: u32| self.idx(x).map_or(0.0, |i| self.perm_value(i));
        if fine.is_empty() { return all.into_iter().max_by_key(|&id| self.idx(id).map_or(0, |i| self.view(i).mv)) }
        fine.into_iter().min_by(|&a, &b| worth(a).total_cmp(&worth(b)))
    }
    /// The cost less that of the permanent: colour by colour, and what is left of its colours like its generic mana.
    pub(crate) fn offering(&self, mut k: Cost, id: u32) -> Cost {
        let Some(i) = self.idx(id) else { return k };
        let m = &self.bf[i];
        if m.copy && self.def(m.card).cost.mv() == 0 || is_token_card(self.def(m.card)) { return k }
        let o = self.def(m.card).cost;
        let mut g = o.g as i32;
        for c in 0..5 { let n = o.c[c].min(k.c[c]); k.c[c] -= n; g += (o.c[c] - n) as i32 }
        k.g = (k.g as i32 - g).max(0) as u8;
        k
    }

    /// Damage was dealt to a permanent: whoever notes it by this source.
    pub(super) fn bitten_by(&mut self, src: &View, to: u32) {
        for i in 0..self.bf.len() {
            let Some(f) = self.def(self.bf[i].card).r.bites.as_ref().filter(|_| !self.bf[i].blank) else { continue };
            if self.fits(f, src, self.bf[i].ctrl, self.bf[i].id) { let x = (self.bf[i].id, to); if !self.named.fifth.bitten.contains(&x) { self.named.fifth.bitten.push(x) } }
        }
    }
    /// A cost with {2/B}{2/R}...: as many of these with one mana of their colour as can be.
    pub(super) fn twos_or_ones(&self, p: u8, hues: &str, cost: Cost, v: &View) -> Cost {
        let of: Vec<usize> = hues.chars().filter_map(|c| crate::db::COLORS.iter().position(|&x| x == c)).collect();
        let mut ways: Vec<u32> = (0..1 << of.len()).collect();
        ways.sort_by_key(|k| std::cmp::Reverse(k.count_ones()));
        let way = |k: u32| { let mut w = cost; for (n, &i) in of.iter().enumerate() { if k >> n & 1 == 1 && w.g > 0 { w.g = w.g.saturating_sub(2); w.c[i] += 1 } } w };
        ways.into_iter().map(way).find(|w| self.can_pay(p, w, Some(v), 0)).unwrap_or(cost)
    }
    /// The greatest toughness among p's creatures.
    pub(crate) fn tallest(&self, p: u8) -> i32 { self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).map(|m| m.t).max().unwrap_or(0).max(0) }
    pub(super) fn can_forage(&self, p: u8, card: CardId) -> bool { !self.many(p, foods(), 0).is_empty() || self.pl[p as usize].gy.len() > 3 && self.pl[p as usize].gy.contains(&card) }
    /// A Food is sacrificed, or three other cards of the graveyard are exiled.
    pub(super) fn forages(&mut self, p: u8, card: CardId) {
        let (food, gy) = (!self.many(p, foods(), 0).is_empty(), self.pl[p as usize].gy.iter().filter(|&&k| k != card).count() >= 3);
        // (cards that are worth something stay there, and a Food is three life)
        let eat = food && (!gy || self.ask_by(p, "Forage: sacrifice a Food, or exile three cards from your graveyard?", Some(card), 2, |_, k| Pick::Text(["Sacrifice a Food", "Exile three cards"][k].into()), |g| {
            let mut v: Vec<f32> = g.pl[p as usize].gy.iter().filter(|&&k| k != card).map(|&k| if g.def(k).types & CREATURE != 0 { 0.2 * g.card_worth(k) } else { 0.0 }).collect();
            v.sort_by(f32::total_cmp);
            (v.iter().take(3).sum::<f32>() < 1.0) as usize
        }) == 0);
        if eat { let v = self.card_view(card, p); self.sac_many(p, foods(), View { id: 0, ..v }, 1) } else { self.exile_from_gy(p, &crate::db::FNum { f: Filter::default(), n: Num::Lit(3) }, 3, card) }
    }
    /// Somebody else than the active player says who attacks (Master Warcraft): their controller says whom.
    pub(super) fn led_attack(&mut self, att: &[(u32, u8)]) -> Option<Vec<(u32, u8)>> {
        let w = self.named.fifth.warcraft.filter(|&w| w != self.active && self.pl[w as usize].alive)?;
        let can: Vec<u32> = self.bf.iter().filter(|m| self.can_attack(m)).map(|m| m.id).collect();
        let n = can.len();
        // (the pilot lets nobody attack)
        let ids = self.choose_perms(w, "Which creatures attack?", None, |_| can.clone(), 0, n, |_| vec![]);
        let opps = self.opps(self.active);
        Some(ids.into_iter().filter_map(|id| Some((id, att.iter().find(|x| x.0 == id).map(|x| x.1).or_else(|| { let i = self.idx(id)?; opps.iter().copied().find(|&q| self.heads_for(&self.bf[i], q)) })?))).collect())
    }

    // ---- effects
    pub(super) fn apply_names5(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::Mirrored { f } => {
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(f, i, me, 0) && g.targetable(i, me)).collect::<Vec<_>>();
                let Some(i) = self.choose_perm(me, "What will the next creatures be copies of?", about, false, ok, |g| ok(g).into_iter().max_by(|&a, &b| g.body_worth(g.bf[a].card).total_cmp(&g.body_worth(g.bf[b].card)))) else { return };
                if self.bf[i].ctrl != me { self.crime(me) }
                say!(self, "    what enters next will be a copy of {}", self.def(self.bf[i].card).name);
                self.named.fifth.mirrored = Some((Box::new(self.bf[i].clone()), None));
            }
            Fx::Relegate { f } => {
                let Some(s) = self.stack.last().copied() else { return };
                let v = self.spell_view(s.card, s.ctrl, s.x, false);
                if s.ctrl == me || !self.fits(f, &v, me, 0) { return }
                self.named.fifth.relegated = true;
                self.snatched = Some((c.src.id, false));
            }
            Fx::Clockspin => {
                #[derive(Clone, Copy)]
                enum At { Perm(u32, crate::db::Counted), Wait(u8, usize) }
                let mut of: Vec<(At, bool)> = vec![];
                for i in 0..self.bf.len() { if self.targetable(i, me) { for (k, _) in self.kinds_on(&self.bf[i]) { for up in [true, false] { of.push((At::Perm(self.bf[i].id, k), up)) } } } }
                for q in 0..self.pl.len() { for (k, x) in self.pl[q].suspended.iter().enumerate() { if !self.def(x.0).r.rebound { for up in [true, false] { of.push((At::Wait(q as u8, k), up)) } } } }
                if !self.is_human(me) { of.truncate(24) }
                if of.is_empty() { return }
                let show = |g: &Game, k: usize| { let (a, up) = of[k]; Pick::Text(format!("{} {}", if up { "One more" } else { "Remove one" }, match a { At::Perm(id, k) => format!("{} counter: {}", k.0, g.def(g.bf[g.idx(id).unwrap()].card).name), At::Wait(q, k) => format!("time counter: {}", g.def(g.pl[q as usize].suspended[k].0).name) })) };
                let go = |g: &mut Game, k: usize| match of[k] {
                    (At::Perm(id, kind), up) => {
                        let Some(i) = g.idx(id) else { return };
                        if g.bf[i].ctrl != me { g.crime(me) }
                        say!(g, "    {} {} counter: {}", if up { "one more" } else { "one less" }, kind.0, g.def(g.bf[i].card).name);
                        if up { g.put_kind(i, kind, 1, me) } else { g.take_kind(i, kind, 1); }
                        g.refresh();
                    }
                    (At::Wait(q, k), up) => {
                        let x = &mut g.pl[q as usize].suspended[k];
                        x.1 += if up { 1 } else { -1 };
                        if x.1 <= 0 {
                            let card = g.pl[q as usize].suspended.remove(k).0;
                            let haste = g.def(card).types & CREATURE != 0;
                            g.cast_free(q, card, q, After::Graveyard, false, haste);
                            g.settle();
                        }
                    }
                };
                let k = self.ask_each(me, "Which counter?", about, of.len(), show, go);
                go(self, k);
            }
            // (each mode for another player: a list of who gets which)
            Fx::Distinct { of } => {
                let opps: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.has(q, |r| r.player_hexproof)).collect();
                if opps.is_empty() { return }
                let n = of.len();
                let mut ways: Vec<Vec<Option<u8>>> = vec![vec![]];
                for _ in 0..n { ways = ways.into_iter().flat_map(|w| opps.iter().map(|&q| Some(q)).chain([None]).filter(|q| q.is_none() || !w.contains(q)).map(|q| { let mut v = w.clone(); v.push(q); v }).collect::<Vec<_>>()).collect() }
                ways.retain(|w| w.iter().any(|q| q.is_some()));
                let (src, it, x) = (c.src, c.it, c.x);
                let go = |g: &mut Game, k: usize| for (m, q) in ways[k].iter().enumerate() {
                    let Some(q) = *q else { continue };
                    say!(g, "    {}: {}", g.name(q), g.words(&of[m]));
                    g.crime(me);
                    let mut c = Ctx { ctrl: me, src, it, that: q, x, n: 0, used: vec![], counting: false };
                    g.run(&of[m], &mut c);
                };
                let show = |g: &Game, k: usize| Pick::Text(ways[k].iter().enumerate().filter_map(|(m, q)| q.map(|q| format!("{}: {}", g.name(q), g.words(&of[m])))).collect::<Vec<_>>().join("; "));
                let k = self.ask_each(me, "Each mode for another opponent:", about, ways.len(), show, go);
                go(self, k);
            }
            Fx::Supernova => {
                let Some(i) = self.idx(c.src.id) else { return };
                let of: Vec<(CardId, u8)> = self.bf[i].kept.iter().copied().filter(|k| self.def(k.0).types & CREATURE != 0).collect();
                let cards: Vec<CardId> = of.iter().map(|x| x.0).collect();
                if !self.sacrificed(i) || of.is_empty() { return }
                let Some(k) = self.choose_card(me, "Which creature enters under your control?", about, false, &cards, |g| (0..cards.len()).max_by(|&a, &b| g.body_worth(cards[a]).total_cmp(&g.body_worth(cards[b])))) else { return };
                let (card, o) = of[k];
                let l = &mut self.pl[o as usize].gone;
                if let Some(n) = l.iter().rposition(|&x| x == card) { l.remove(n); }
                let id = self.enter(card, o, me, 0, false, false, None);
                if let Some(i) = self.idx(id) { self.add_counters(i, 2); self.refresh() }
            }
            Fx::DoomPile { n } => {
                let q = me as usize;
                let mut of: Vec<CardId> = self.pl[q].library.iter().chain(&self.pl[q].gy).copied().collect();
                of.sort();
                let mut pile: Vec<CardId> = vec![];
                for k in 0..*n as usize {
                    if of.is_empty() { break }
                    let title = format!("Card {} of your new library, from the top:", k + 1);
                    let Some(k) = self.choose_card(me, &title, about, false, &of, |g| (0..of.len()).max_by(|&a, &b| g.want(me, of[a]).total_cmp(&g.want(me, of[b])))) else { break };
                    pile.push(of.remove(k));
                }
                say!(self, "    {} keeps {} cards, the rest is exiled", self.name(me), pile.len());
                let o = &mut self.pl[q];
                o.gone.append(&mut of);
                (o.library, o.gy) = (pile.into_iter().rev().collect(), vec![]);
                (o.known_top, o.topped, o.plan) = (true, true, None);
                self.hoarded(me);
            }
            Fx::Martyr => {
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & (CREATURE | PLANESWALKER) != 0 && !is_battle(g.bf[i].types)).collect::<Vec<_>>();
                // (what can't be destroyed, else what is missed least)
                let Some(i) = self.choose_perm(me, "All damage goes to which of them?", about, false, ok, |g| ok(g).into_iter().max_by(|&a, &b| { let v = |i: usize| (g.bf[i].kw & INDESTRUCTIBLE != 0 && g.bf[i].types & CREATURE != 0) as i32 as f32 * 50.0 - g.perm_value(i); v(a).total_cmp(&v(b)) })) else { return };
                say!(self, "    all damage to {} and what they have goes to {}", self.name(me), self.def(self.bf[i].card).name);
                self.pl[me as usize].grace = Some(self.bf[i].id);
            }
            Fx::Deadly => if let Some(s) = self.stack.last().filter(|s| s.ctrl == me) { let k = s.card; say!(self, "    {} has deathtouch and lifelink", self.def(k).name); self.named.fifth.deadly = Some(k) },
            // (a choice about the spell that waits: judged with what it does)
            Fx::Versed { of } => {
                let real = self.depth;
                let (src, it, that, x) = (c.src, c.it, c.that, c.x);
                let go = |g: &mut Game, k: usize| {
                    let mut c = Ctx { ctrl: me, src, it, that, x, n: 0, used: vec![], counting: false };
                    g.run(&of[k], &mut c);
                    if g.depth > real { if let Some(s) = g.stack.pop().filter(|s| s.ctrl == me) { g.resolve_spell_inner(me, s.card, s.x, false); g.settle() } }
                };
                let k = self.ask_each(me, "Choose one", about, of.len(), |g, k| Pick::Text(g.words(&of[k])), go);
                go(self, k);
            }
            Fx::Heading => {
                let n = self.pl.len() as u8;
                let near = |g: &Game, left: bool| (1..n).map(|k| if left { (me + k) % n } else { (me + n - k) % n }).find(|&q| g.pl[q as usize].alive).unwrap_or(me);
                let force = |g: &Game, q: u8| g.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).map(|m| m.p.max(0)).sum::<i32>();
                // (with "left" only the player to the right can attack me)
                let k = self.ask_by(me, "Everybody attacks only the next opponent to the:", about, 2, |g, k| Pick::Text(format!("{} ({} can attack you)", ["Left", "Right"][k], g.name(near(g, k == 1)))), |g| (force(g, near(g, false)) > force(g, near(g, true))) as usize);
                say!(self, "    until {}'s next turn everybody attacks only the next opponent to the {}", self.name(me), ["left", "right"][k]);
                self.named.fifth.heading = Some((k == 0, me));
            }
            Fx::Warcraft => { say!(self, "    {} chooses how creatures attack and block this turn", self.name(me)); self.named.fifth.warcraft = Some(me); self.named.more.marshal = Some(me) }
            // (the copy of a spell with one target, for a target of its own)
            Fx::Resound => {
                let Some(s) = self.stack.last().copied().filter(|s| s.ctrl == me && self.def(s.card).types & (INSTANT | SORCERY) != 0) else { return };
                let mut of = self.lone_targets(me, s.card, s.x).unwrap_or_default();
                if of.is_empty() { return self.copy_spell(me, s.card, s.x) }
                if !self.is_human(me) {
                    let hurts = self.hurts(s.card, s.x);
                    of.retain(|&t| self.idx(t).is_none_or(|i| self.unwanted(i, me) == hurts));
                    of.sort_by(|&a, &b| { let v = |t: u32| self.idx(t).map_or(0.0, |i| self.perm_value(i).abs()); v(b).total_cmp(&v(a)) });
                    of.truncate(8);
                    if of.is_empty() { of.push(c.it.id) }
                }
                let go = |g: &mut Game, k: usize| {
                    let was = (g.force.replace(of[k]), g.lone.replace((s.card, of[k])));
                    g.copy_spell(me, s.card, s.x);
                    (g.force, g.lone) = was;
                };
                let k = self.ask_each(me, "The copy is for:", Some(s.card), of.len(), |_, k| if of[k] & PLAYER != 0 { Pick::Player((of[k] & 7) as u8) } else { Pick::Perm(of[k]) }, go);
                go(self, k);
            }
            Fx::Plume => if let Some(s) = self.stack.last().copied().filter(|s| s.ctrl == me && self.def(s.card).types & (INSTANT | SORCERY) != 0) {
                if !self.named.fifth.plumes.contains(&(me, s.card)) { self.named.fifth.plumes.push((me, s.card)) }
            },
            Fx::Interred => {
                let ok = |g: &Game, q: u8, _: CardId| g.idx(c.src.id).is_some() && (q == me || !g.has(q, |r| r.player_hexproof));
                let r = self.idx(c.src.id).and_then(|i| self.def(self.bf[i].card).r.kept_play.as_ref());
                let Some((q, k)) = self.choose_grave(me, "Exile which card?", about, false, ok, |g| {
                    let v = |q: u8, k: CardId| if q == me { if r.is_some_and(|r| r.f.as_ref().is_some_and(|f| g.fits(f, &g.card_view(k, me), me, 0))) { 1.0 + g.card_worth(k) } else { -5.0 } } else { 0.3 * g.card_worth(k) };
                    (0..g.pl.len() as u8).filter(|&q| g.pl[q as usize].alive && ok(g, q, 0)).flat_map(|q| (0..g.pl[q as usize].gy.len()).map(move |k| (q, k))).max_by(|a, b| v(a.0, g.pl[a.0 as usize].gy[a.1]).total_cmp(&v(b.0, g.pl[b.0 as usize].gy[b.1])))
                }) else { return };
                if q != me { self.crime(me) }
                let card = self.pl[q as usize].gy.remove(k);
                say!(self, "    {} is exiled from {}'s graveyard", self.def(card).name, self.name(q));
                self.exile_under(me, c.src.id, card, q);
                self.hoarded(q);
            }
            Fx::Pilfer => {
                let q = c.that;
                let Some(card) = self.pop_top(q) else { return };
                say!(self, "    {} exiles the top card of {}'s library face down", self.name(me), self.name(q));
                self.exile_under(me, c.src.id, card, q);
                self.hoarded(q);
            }
            Fx::LichCall => {
                let turn = self.turn;
                let open = |g: &mut Game, q: u8, card: CardId| g.pl[me as usize].exile.push(Playable { card, until: turn, burn: 0, free: false, owner: q, any: false, by: names3::BURIED });
                let ok = |g: &Game, q: u8, k: CardId| g.def(k).types & CREATURE != 0 && (q == me || !g.has(q, |r| r.player_hexproof));
                let Some((q, k)) = self.choose_grave(me, "You may cast which creature card this turn?", about, false, ok, |g| {
                    let all = (0..g.pl.len() as u8).filter(|&q| g.pl[q as usize].alive).flat_map(|q| g.pl[q as usize].gy.iter().enumerate().map(move |(k, &x)| (q, k, x))).filter(|x| ok(g, x.0, x.2));
                    all.map(|(q, k, x)| { let mut h = g.probe(); open(&mut h, q, x); let n = h.pl[me as usize].exile.len() - 1; let can = [0, 1].iter().any(|&x| h.legal(me, Action::Cast(From::Exile(n), x))); (g.body_worth(x) + 100.0 * can as i32 as f32, (q, k)) }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
                }) else { return };
                let card = self.pl[q as usize].gy[k];
                if q != me { self.crime(me) }
                say!(self, "    {} may cast {} this turn", self.name(me), self.def(card).name);
                open(self, q, card);
                self.named.fifth.havens.push((c.src.id, card));
            }
            Fx::Encores { f } => {
                let mut of: Vec<CardId> = self.pl[me as usize].gy.iter().copied().filter(|&k| self.fits(f, &self.card_view(k, me), me, 0)).collect();
                of.sort();
                of.dedup();
                let price = |g: &Game, k: CardId| Cost { g: g.def(k).mv.max(0) as u8, ..Cost::default() };
                of.retain(|&k| self.can_pay(me, &price(self, k), None, 0));
                if of.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(&card) = of.get(k) {
                    say!(g, "    encore: {}", g.def(card).name);
                    g.pay(me, &price(g, card), None, 0);
                    static E: Fx = Fx::Encore;
                    let v = g.card_view(card, me);
                    let mut c = g.ctx(me, v);
                    g.run(std::slice::from_ref(&E), &mut c);
                };
                let k = self.ask_each(me, "Encore for which card?", about, of.len() + self.is_human(me) as usize, |_, k| or_none(of.get(k).map(|&k| Pick::Card(k))), go);
                go(self, k);
            }
            Fx::OnceAgain { n } => self.named.more.veil.push((c.src.id, *n as u8)),
            Fx::Empower { n } => {
                let n = self.num(n, c);
                let jace = self.db.index["Jace"];
                let mine = |g: &Game| g.bf.iter().filter(|m| m.ctrl == me && m.types & PLANESWALKER != 0 && !is_battle(m.types) && (is_token_card(g.def(m.real())) || m.copy) && (m.card == jace || g.def(m.card).kind_of("Jace"))).map(|m| m.id).collect::<Vec<_>>();
                if mine(self).is_empty() { self.enter(jace, me, me, 0, false, false, None); }
                let of = mine(self);
                let k = if of.len() < 2 { 0 } else { self.ask_by(me, "Loyalty counters on which Jace?", about, of.len(), |_, k| Pick::Perm(of[k]), |_| 0) };
                if let Some(i) = of.get(k).and_then(|&x| self.idx(x)) { self.put_kind(i, crate::db::Counted("loyalty"), n, me); self.refresh() }
            }
            Fx::Dominion => {
                let (q, mut left) = (c.that as usize, c.x);
                loop {
                    let of: Vec<CardId> = self.pl[q].gy.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0 && self.def(k).mv <= left).collect();
                    if of.is_empty() || self.over { break }
                    let Some(k) = self.choose_card(me, &format!("Onto the battlefield: which creature? ({left} mana value left)"), about, true, &of, |g| (0..of.len()).max_by(|&a, &b| g.body_worth(of[a]).total_cmp(&g.body_worth(of[b])))) else { break };
                    let card = of[k];
                    left -= self.def(card).mv;
                    if let Some(n) = self.pl[q].gy.iter().rposition(|&x| x == card) { self.pl[q].gy.remove(n); }
                    self.crime(me);
                    say!(self, "    {} comes under {}'s control", self.def(card).name, self.name(me));
                    self.place = Some(Place::Graveyard);
                    self.enter(card, q as u8, me, 0, false, false, None);
                }
                self.refresh();
            }
            Fx::Expunge { n } => {
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.has(q, |r| r.player_hexproof)).collect();
                let w = self.weights(me);
                let Some(q) = self.choose_player(me, "Whose cards?", about, &of, |_| of.iter().copied().max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize]))) else { return };
                self.crime(me);
                // (the names of that deck: what everybody has seen of it lies elsewhere)
                let d = self.deck(q);
                let mut names: Vec<CardId> = d.cards.iter().copied().filter(|&k| self.def(k).types & BASIC == 0 && !self.pl[q as usize].gone.contains(&k) && !self.bf.iter().any(|m| m.owner == q && m.real() == k)).collect();
                names.sort();
                names.dedup();
                let Some(k) = self.choose_card(me, "Name a card:", about, false, &names, |g| (0..names.len()).max_by(|&a, &b| g.card_worth(names[a]).total_cmp(&g.card_worth(names[b])))) else { return };
                let card = names[k];
                say!(self, "    names {}", self.def(card).name);
                let mut left = *n;
                let o = &mut self.pl[q as usize];
                for z in [&mut o.gy, &mut o.hand, &mut o.library] { while left > 0 { let Some(k) = z.iter().position(|&x| x == card) else { break }; z.remove(k); left -= 1; } }
                let found = *n - left;
                for _ in 0..found { o.gone.push(card) }
                say!(self, "    {found} of them {} exiled", if found == 1 { "is" } else { "are" });
                self.shuffle_library(q);
                if found > 0 { self.hoarded(q) }
            }
            Fx::Recite => {
                let Some(i) = self.idx(c.src.id) else { return };
                if self.bf[i].kept.is_empty() { return }
                let k = self.rng.below(self.bf[i].kept.len());
                let one = self.bf[i].kept[k];
                say!(self, "    {} is chosen at random", self.def(one.0).name);
                self.bf[i].kept.remove(k);
                let mut l = vec![one];
                if !self.cast_one(me, &mut l, 99, After::Graveyard) { if let Some(i) = self.idx(c.src.id) { self.bf[i].kept.push(one) } else { self.pl[one.1 as usize].gone.push(one.0) } }
            }
            Fx::Theorize => {
                let Some(w) = self.named.fifth.tossed.iter().filter(|x| x.0 == me).map(|x| x.2).min() else { return };
                let mut of: Vec<CardId> = self.named.fifth.tossed.iter().filter(|x| x.0 == me && x.2 == w).map(|x| x.1).filter(|k| self.def(*k).types & LAND == 0 && self.pl[me as usize].gy.contains(k)).collect();
                self.named.fifth.tossed.retain(|x| !(x.0 == me && x.2 == w));
                of.sort();
                of.dedup();
                let turn = self.turn;
                let open = |g: &mut Game, card: CardId| { let q = &mut g.pl[me as usize]; if let Some(k) = q.gy.iter().rposition(|&x| x == card) { q.gy.remove(k); } q.exile.push(Playable { card, until: turn, burn: 0, free: false, owner: me, any: false, by: 0 }) };
                // (only what it can cast now, or it would be lost)
                let can = |g: &Game, card: CardId| { let mut h = g.probe(); open(&mut h, card); let n = h.pl[me as usize].exile.len() - 1; [0, 1, 2].iter().any(|&x| h.legal(me, Action::Cast(From::Exile(n), x))) };
                let Some(k) = self.choose_card(me, "Exile which card? You may cast it this turn.", about, true, &of, |g| (0..of.len()).filter(|&k| can(g, of[k])).max_by(|&a, &b| g.card_worth(of[a]).total_cmp(&g.card_worth(of[b])))) else { return };
                say!(self, "    {} is exiled and may be cast this turn", self.def(of[k]).name);
                open(self, of[k]);
                self.hoarded(me);
            }
            Fx::HandFree { f } => {
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, c.src.id) && g.castable_free(me, k);
                let best = |g: &Game| { let h = &g.pl[me as usize].hand; (0..h.len()).filter(|&k| ok(g, h[k])).map(|k| (g.free_gain(me, h[k]), k)).filter(|x| x.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1) };
                let Some(k) = self.choose_hand(me, "Cast which card without paying its mana cost?", about, true, ok, best) else { return };
                let card = self.pl[me as usize].hand.remove(k);
                self.from_hand = true;
                self.cast_free(me, card, me, After::Graveyard, false, false);
                self.from_hand = false;
            }
            Fx::NoWalkers => c.used.extend(self.bf.iter().filter(|m| m.types & (PLANESWALKER | CREATURE) == PLANESWALKER).map(|m| m.id)),
            Fx::HasteSpell => if let Some(s) = self.stack.last().filter(|s| s.ctrl == me) { let k = s.card; self.named.fifth.hasty.push((me, k)) },
            Fx::NoCreatures => c.used.extend(self.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| m.id)),
            Fx::NotIt => c.used.push(c.it.id),
            Fx::ShuffleTheirs => { self.shuffle_library(c.that); let o = &mut self.pl[c.that as usize]; (o.known_top, o.topped, o.plan) = (false, false, None); say!(self, "    {} shuffles", self.name(c.that)) }
            Fx::Yield => {
                let mut gone: Vec<(u32, CardId, u8, bool)> = vec![];
                for q in self.opps(me) {
                    let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                    let Some(i) = self.choose_perm(q, "Exile which creature of yours?", about, false, ok, |g| ok(g).into_iter().min_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))) else { continue };
                    let m = &self.bf[i];
                    gone.push((m.id, m.real(), m.owner, m.copy || is_token_card(self.def(m.real())) || !m.pile.is_empty() || self.is_commander(m)));
                }
                self.leave_together(&gone.iter().map(|x| x.0).collect::<Vec<_>>(), How::Exile);
                for (_, card, o, no) in gone {
                    let (Some(i), false) = (self.idx(c.src.id), no) else { continue };
                    let l = &mut self.pl[o as usize].gone;
                    if let Some(k) = l.iter().rposition(|&x| x == card) { l.remove(k); self.bf[i].kept.push((card, o)) }
                }
            }
            Fx::Cocoon { name } => {
                if self.swarms(me, c.it.card) { return }
                say!(self, "    {} gets a copy of {}, a Food", self.name(me), self.def(c.it.card).name);
                let food = blocks::Shape { only: true, sole: true, types: ARTIFACT, subs: self.db.sub_bit("Food"), lasting: true, copied: true, ..Default::default() };
                self.garb = Some(Box::new(events::Garb { shapes: vec![food], also: Some(self.db.index[name]), ..Default::default() }));
                self.token_copy = Some(None);
                self.enter(c.it.card, me, me, 0, false, false, None);
                self.refresh();
            }
            Fx::Fling { n } => {
                // (what is attached to the source and gives it this ability)
                let host = c.src.id;
                let Some(e) = self.bf.iter().find(|m| m.attached == host && self.def(m.card).loans.iter().any(|&k| self.def(k).r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Fling { .. }))))).map(|m| m.id) else { return };
                let i = self.idx(e).unwrap();
                self.bf[i].attached = 0;
                let v = self.view(i);
                let n = self.num(n, c);
                static F: std::sync::OnceLock<Vec<Fx>> = std::sync::OnceLock::new();
                let fx = F.get_or_init(|| vec![Fx::Damage { n: Num::X, to: Sel::AnyTarget, by_it: false }]);
                let mut c = Ctx { x: n, ..self.ctx(me, v) };
                self.run(fx, &mut c);
                if let Some(i) = self.idx(e) { self.leave(i, How::Bounce) }
                self.refresh();
            }
            _ => unreachable!(),
        }
    }
}
fn foods() -> &'static Filter { static F: std::sync::OnceLock<Filter> = std::sync::OnceLock::new(); F.get_or_init(|| Filter::try_from("Food".to_string()).unwrap()) }
fn is_token_card(d: &crate::db::Card) -> bool { d.token }
