//! Flickering (exile a permanent and return it), copies of triggered abilities and the loop they make with a flicker that untaps what
//! pays for the next copy, more and fewer enter triggers, detain, warp, counterspells on the battlefield. A child module of game.rs.
use super::*;
use crate::say;

/// Rounds of a loop that are played out: afterwards more of the same changes nothing that matters.
const ROUNDS: usize = 90;
/// Rounds at most, however much there is to return.
const SWEEP: usize = 1000;
/// Cards a loop leaves in the library.
const KEEP: usize = 15;
/// And at least, if that takes the last of the opponents' boards.
const FEW: usize = 5;
/// When a loop takes what is better left for the end (`armed`): after the lands, and after everything.
const LATE: f32 = -400.0;
const LAST: f32 = -700.0;

impl Game {
    /// --- late: these have become targets (not what exiles itself)
    fn aimed_flick(&mut self, v: Vec<u32>, me: u8, src: u32) -> Vec<u32> {
        if !(self.any.tells || self.any.late) { return v }
        let n = self.by_spell as i32;
        v.into_iter().filter(|&id| id == src || self.idx(id).is_some_and(|i| self.touched(i, me, n).is_some())).collect()
    }
    pub(super) fn apply_brago(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Flicker { f, n, may, under_you, later, exact, plus, loyal, every } => {
                let plus = &(*plus as u8 | (*loyal as u8) << 1);
                // --- named3
                if *every {
                    let ids: Vec<u32> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, c.src.id)).map(|i| self.bf[i].id).collect();
                    self.flick_saves = None;
                    return self.flick(&ids, me, *under_you, *later, *plus);
                }
                // (Dualcaster Mage copying a flicker of itself never ends: a trial needn't see all of it)
                if self.depth > 0 { self.flicks += 1; if self.flicks > 12 { return } }
                if self.is_human(me) {
                    let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id) && g.flick_only.as_ref().is_none_or(|o| o.contains(&g.bf[i].id))).map(|i| g.bf[i].id).collect::<Vec<_>>();
                    let (have, most) = (of(self).len(), *n as usize);
                    if have < if *exact { most } else { 1 } { self.pl[me as usize].no_target = true; return }
                    let least = if *exact { most } else if *may || most > 9 { 0 } else { 1 };
                    let title = if *later { "Exile which # until the end step?" } else if most == 1 { "Exile which # and return it?" } else { "Exile which of these and return them?" };
                    let saves = self.flick_saves.take();
                    let v = self.choose_perms(me, title, Some(c.src.card), of, least, most, |g| {
                        let sets = g.saving(saves, g.flick_options(me, f, *n, *may, *exact, c.src.id));
                        if sets.is_empty() { return vec![] }
                        sets[g.try_each(me, sets.len(), |g, k| { g.flick(&sets[k], me, *under_you, *later, *plus); })].clone()
                    });
                    let v = self.aimed_flick(v, me, c.src.id);
                    return self.flick(&v, me, *under_you, *later, *plus);
                }
                let saves = self.flick_saves.take();
                let sets = self.saving(saves, self.flick_options(me, f, *n, *may, *exact, c.src.id));
                if sets.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| { g.flick(&sets[k], me, *under_you, *later, *plus); };
                // (no trials within trials: these triggers come in dozens)
                let k = if self.depth > 0 {
                    let some = sets[0].iter().any(|&id| self.flick_gain(self.idx(id).unwrap()) > 0.0);
                    if *may && !some { sets.len() - 1 } else { 0 }
                } else if let Some(blocks) = self.fighting.take() {
                    // (an attacker that leaves deals no damage)
                    let w = self.weights(me);
                    let v = |k: usize| { let mut g = self.probe(); go(&mut g, k); g.settle(); if !g.over { g.fight_on(blocks.as_deref()) } g.score(me, &w) };
                    (0..sets.len()).map(|k| (k, v(k))).fold((0, f32::MIN), |a, b| if b.1 > a.1 + 0.01 { b } else { a }).0
                } else if self.active != me || self.ending { self.try_each(me, sets.len(), go) } else {
                    // what the untapped mana still buys counts
                    let w = self.weights(me);
                    let v = |k: usize| { let mut g = self.probe(); go(&mut g, k); g.settle(); g.score(me, &w) + if g.over { 0.0 } else { g.prospects(me) } };
                    if sets.len() < 2 { 0 } else { (0..sets.len()).map(|k| (k, v(k))).fold((0, f32::MIN), |a, b| if b.1 > a.1 + 0.01 { b } else { a }).0 }
                };
                let v = self.aimed_flick(sets[k].clone(), me, c.src.id);
                self.flick(&v, me, *under_you, *later, *plus);
            }
            // only while a trigger waits to resolve (`copy_trigger_window`)
            Fx::CopyTrigger => {}
            Fx::ExileNamesakes { f } => {
                let name = |g: &Game, i: usize| g.bf[i].card;
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
                let best = self.choose_perm(me, "Exile which #, with all others of its name?", Some(c.src.card), true, of, |g| {
                    let w = g.weights(me);
                    let v = |i: usize| if g.side(i) == me { -g.perm_value(i) } else { (w[g.side(i) as usize] + 0.15) * g.perm_value(i) * if g.acid_on(i, me) { 0.05 } else { 1.0 } };
                    of(g).into_iter().filter(|&i| g.side(i) != me && !g.dear(i, me)).filter_map(|i| {
                        let all = || (0..g.bf.len()).filter(|&j| name(g, j) == name(g, i));
                        if all().any(|j| g.bf[j].ctrl != me && g.in_turn(j, me).is_none()) { return None }
                        Some((i, all().map(v).sum::<f32>(), g.in_turn(i, me)?))
                    }).filter(|x| x.1 > 0.0).map(|x| (x.0, x.1 + x.2)).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
                });
                self.doom = Some(How::ExileUntil);
                let there = best.and_then(|i| self.targeted(i, me));
                self.doom = None;
                let Some(i) = there else { return };
                let card = name(self, i);
                let ids: Vec<u32> = self.bf.iter().filter(|m| m.card == card).map(|m| m.id).collect();
                let mut back = vec![];
                for m in self.bf.iter().filter(|m| ids.contains(&m.id)) {
                    // --- xyris and ivy (each card of a merged permanent)
                    if !m.pile.is_empty() { back.extend(m.cards().into_iter().filter(|&c| !self.deck(m.owner).leads(c)).map(|c| (c, m.owner))); continue }
                    let real = m.real();
                    if !self.def(real).token && !m.copy && !m.myriad && !self.is_commander(m) && !self.uproots(m, real) { back.push((real, m.owner)) }
                }
                self.leave_together(&ids, How::ExileUntil);
                match self.idx(c.src.id) {
                    Some(k) => self.bf[k].exiled.extend(back),
                    None => for (k, q) in back { self.pl[q as usize].gone.push(k) },
                }
            }
            Fx::Detain { to } => for id in self.aim_perms(Some(0), "Detain which #?", to, c) {
                let Some(mut i) = self.idx(id) else { continue };
                if matches!(to, Sel::Target(_)) { match self.targeted(i, me) { Some(k) => i = k, None => continue } }
                say!(self, "    detains {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                self.bf[i].detained = Some(me);
            },
            Fx::Levy { n } => {
                self.pl[me as usize].levy += n;
                say!(self, "    opponents' spells cost {} more until {}'s next turn", self.pl[me as usize].levy, self.name(me));
            }
            Fx::FlashTurn => self.pl[me as usize].flash = true,
            Fx::CumulativeUpkeep => {
                let Some(i) = self.idx(c.src.id) else { return };
                self.bf[i].charge += 1;
                let n = self.bf[i].charge;
                let cost = Cost { g: n as u8, ..Cost::default() };
                // worth it while the rest of the mana still does something
                let spare = self.mana_available(me) - n;
                let title = self.titled(me, || format!("Pay {{{n}}} to keep it?"));
                if self.can_pay(me, &cost, None, 0) && self.choose_may(me, &title, Some(c.src.card), |_| (n <= 2 || spare >= n) && n <= 4) {
                    say!(self, "    {} pays {n}", self.name(me));
                    self.pay(me, &cost, None, 0);
                } else {
                    say!(self, "    {} sacrifices {}", self.name(me), self.def(c.src.card).name);
                    self.leave(i, How::Sacrifice);
                }
            }
            Fx::Deploy { f, mv, tapped } => {
                let n = self.num(mv, c);
                let mut all: Vec<CardId> = self.pl[me as usize].hand.iter().copied().filter(|&k| self.def(k).mv <= n && self.fits(f, &self.card_view(k, me), me, 0)).collect();
                all.sort_by_key(|&k| (-self.def(k).mv, k));
                all.dedup();
                if !self.is_human(me) { all.truncate(6) }
                if all.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) {
                    let h = &mut g.pl[me as usize].hand;
                    let at = h.iter().position(|&x| x == card).unwrap();
                    h.remove(at);
                    say!(g, "    puts {} onto the battlefield", g.def(card).name);
                    g.enter(card, me, me, 0, *tapped, false, None);
                };
                let k = if self.depth > 0 { 0 } else { self.ask_each(me, "Put which card from your hand onto the battlefield?", Some(c.src.card), all.len() + 1, |_, k| or_none(all.get(k).map(|&k| Pick::Hand(k))), go) };
                go(self, k);
            }
            Fx::HideBest { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let best = |g: &Game| { let v = |k: usize| g.want(me, seen[k]) + g.combo_gain(me, seen[k]); (0..seen.len()).max_by(|&a, &b| v(a).total_cmp(&v(b))) };
                if let (Some(k), Some(i)) = (self.choose_seen(me, "Hide which of these cards?", Some(c.src.card), false, &seen, |_, _| true, best), self.idx(c.src.id)) {
                    self.bf[i].hidden = Some(seen.remove(k));
                    self.bf[i].hid_of = me;
                }
                self.to_bottom(me, seen);
            }
            Fx::ManifestDread { n } => for _ in 0..self.num(n, c) {
                let mut seen: Vec<CardId> = (0..2).filter_map(|_| self.pop_top(me)).collect();
                // a creature can be turned up, or flickered, later: the bigger one; else what is wanted least
                let best = |g: &Game| (0..seen.len()).max_by(|&a, &b| {
                    let v = |k: usize| { let d = g.def(seen[k]); if d.types & CREATURE != 0 { 10.0 + d.mv as f32 } else { -g.want(me, seen[k]) } };
                    v(a).total_cmp(&v(b))
                });
                let Some(k) = self.choose_seen(me, "Put which card onto the battlefield face down? (the other goes to the graveyard)", Some(c.src.card), false, &seen, |_, _| true, best) else { return };
                let card = seen.remove(k);
                for k in seen { self.to_gy(me, k) }
                say!(self, "    {} manifests dread", self.name(me));
                self.face_down = Some(card);
                self.enter(self.db.index["Manifest 2/2"], me, me, 0, false, false, None);
            },
            Fx::StunTarget { f } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
                let may = self.is_human(me) && self.optional(c, "stun");
                let best = self.choose_perm(me, "Put a stun counter on which #?", Some(c.src.card), may, of, |g| of(g).into_iter().filter(|&i| g.bf[i].ctrl != me).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b))));
                if let Some(i) = best.and_then(|i| self.targeted(i, me)) {
                    say!(self, "    a stun counter on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                    self.bf[i].stun += self.swelled(i, 1, false);
                }
            }
            Fx::Encore => {
                let Some(k) = self.pl[me as usize].gy.iter().position(|&x| x == c.src.real) else { return };
                let card = self.pl[me as usize].gy.remove(k);
                self.pl[me as usize].gone.push(card);
                self.as_one(|g| for _ in g.opps(me) {
                    g.token_copy = Some(Some(How::Sacrifice));
                    g.enter(card, me, me, 0, false, true, None);
                });
            }
            _ => unreachable!(),
        }
    }

    // ---- flicker
    /// Exiles these permanents together and returns them (tokens don't come back). `later`: at the beginning of the next end step.
    pub fn flicker(&mut self, ids: &[u32], by: u8, under_you: bool, later: bool) {
        let mut back: Vec<(CardId, u8, u8)> = vec![];
        for &id in ids {
            let Some(i) = self.idx(id) else { continue };
            let m = &self.bf[i];
            // a face-down card or the other side of one comes back as its front face
            let card = m.real();
            // --- xyris and ivy (a merged permanent: each of its cards)
            if !m.pile.is_empty() { back.extend(m.cards().into_iter().map(|c| (c, m.owner, if under_you { by } else { m.owner }))); continue }
            if self.def(card).token || m.copy || m.myriad || m.unearthed || self.def(card).types & PERMANENT == 0 { continue }
            back.push((card, m.owner, if under_you { by } else { m.owner }));
        }
        // --- named3
        let plus = std::mem::take(&mut self.named.third.plus);
        self.flicked = !later;
        self.leave_together(ids, How::Exile);
        self.flicked = false;
        // they are in exile, a commander in the command zone: take them back out
        back.retain(|&(card, owner, _)| {
            if self.call_out(owner, card) { return true }
            let q = &mut self.pl[owner as usize];
            q.gone.iter().rposition(|&k| k == card).map(|k| q.gone.remove(k)).is_some()
        });
        // together: what counts the others entering is there first, Auras last
        back.sort_by_key(|b| { let r = &self.def(b.0).r; (r.equip.as_ref().is_some_and(|q| q.aura.is_some()), !(r.enter_double.is_some() || r.enter_mute), !r.trig.iter().any(|t| t.on == Ev::Enter), r.clone.is_some()) });
        // (a pilot's trial looks at once at what comes back)
        if later && self.depth == 0 { if plus > 0 { self.named.third.grown.extend(back.iter().map(|b| (b.0, plus))) } self.comeback.extend(back); return }
        // --- staples
        self.arms.flicked.clear();
        self.as_one(|g| for (card, owner, ctrl) in back { let id = g.enter(card, owner, ctrl, 0, false, false, None); if plus > 0 { g.plussed(id, plus) } if g.any.arms { g.arms.flicked.push(id) } });
    }
    /// Eerie Interlude's second half.
    pub(super) fn cards_come_back(&mut self) {
        for (card, owner, ctrl) in std::mem::take(&mut self.comeback) {
            if !self.pl[owner as usize].alive || !self.pl[ctrl as usize].alive { continue }
            say!(self, "    {} returns", self.def(card).name);
            let id = self.enter(card, owner, ctrl, 0, false, false, None);
            // --- named3
            if let Some(k) = self.named.third.grown.iter().position(|k| k.0 == card) { let (_, plus) = self.named.third.grown.remove(k); self.plussed(id, plus) }
        }
    }
    /// The same if the flicker is cast to save a permanent: that one goes in any case (no trial of the flicker sees what is aimed at it).
    /// Others go along only when nobody attacks any more: until the end step they neither block nor fight.
    fn saving(&self, id: Option<u32>, sets: Vec<Vec<u32>>) -> Vec<Vec<u32>> {
        let Some(id) = id.filter(|&x| self.idx(x).is_some()) else { return sets };
        let mut out = vec![vec![id]];
        if self.phase == Phase::Main2 || self.end_step {
            for mut s in sets { if !s.contains(&id) { s.push(id) } if !out.contains(&s) && s.len() > 1 { out.push(s) } }
        }
        out
    }
    /// The sets of permanents worth trying for a flicker.
    fn flick_options(&self, p: u8, f: &Filter, n: i32, may: bool, exact: bool, src: u32) -> Vec<Vec<u32>> {
        let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.targetable(i, p) && self.fits_at(f, i, p, src))
            .filter(|&i| self.flick_only.as_ref().map_or(true, |o| o.contains(&self.bf[i].id)))
            .map(|i| (self.flick_gain(i), self.bf[i].id)).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        if n > 9 {
            // those that gain; then without, or with, those that hold others' cards
            let good: Vec<u32> = all.iter().filter(|x| x.0 > 0.0).map(|x| x.1).collect();
            let held: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && !(m.exiled.is_empty() && m.owed.is_empty())).map(|m| m.id).filter(|id| all.iter().any(|x| x.1 == *id)).collect();
            let mut out = vec![good.clone()];
            if !held.is_empty() {
                let less: Vec<u32> = good.iter().copied().filter(|x| !held.contains(x)).collect();
                let mut more = less.clone();
                more.extend(&held);
                for o in [less, more] { if !out.contains(&o) { out.push(o) } }
            }
            // with few cards left
            if self.pl[p as usize].library.len() < 2 * KEEP {
                let dry: Vec<u32> = good.iter().copied().filter(|&x| !self.draws(self.idx(x).unwrap())).collect();
                if !out.contains(&dry) { out.push(dry) }
            }
            return out;
        }
        if n == 2 {
            if all.len() < 2 { return vec![] }
            let mut seen = vec![];
            all.retain(|x| { let k = self.bf[self.idx(x.1).unwrap()].card; seen.iter().filter(|&&s| s == k).count() < 2 && { seen.push(k); true } });
            all.truncate(5);
            let mut out = vec![];
            for i in 0..all.len() { for j in i + 1..all.len() { out.push(vec![all[i].1, all[j].1]) } }
            return out;
        }
        let _ = exact;
        let mut seen = vec![];
        all.retain(|x| { let k = self.bf[self.idx(x.1).unwrap()].card; !seen.contains(&k) && { seen.push(k); true } });
        all.truncate(5);
        let mut out: Vec<Vec<u32>> = all.into_iter().map(|x| vec![x.1]).collect();
        if may && !out.is_empty() { out.push(vec![]) }
        out
    }
    /// A creature that enters without being cast is exiled instead (Containment Priest).
    fn bars(&self, d: &Card) -> bool { self.law & PRIEST != 0 && d.types & CREATURE != 0 }
    /// Within a loop: a target whose ward would take the mana for the next copy, or that costs too much life. For a ward life is paid for what
    /// puts the price on the others, not for each of them; for a trigger that punishes the aim (Thunderbreak Regent) down to the last point,
    /// if the loop has no end: what is left on the battlefield would take more.
    pub(crate) fn dear(&self, i: usize, p: u8) -> bool {
        if self.bf[i].ctrl == p || self.is_human(p) { return false }
        let life = self.pl[p as usize].life - self.owing;
        // (nor does anybody aim at what costs the last life)
        if !self.copying { return life <= 12 && self.bite(i, p) >= life }
        let bite = self.bite(i, p);
        if bite > 0 && life - bite < if self.no_end == Some(p) { 1 } else { 10 } { return true }
        let Some((id, k)) = self.trigger_copier(p) else { return false };
        let (m, d) = (&self.bf[i], self.def(self.bf[i].card));
        let copy = self.idx(id).map_or(0, |j| self.def(self.bf[j].card).r.act[k].cost.mv());
        if self.ward_of(i).is_some_and(|w| self.mana_available(p) < w.mv() + copy) { return true }
        let own = if m.blank { 0 } else { d.r.ward_life };
        let lent = self.lent_ward(i);
        if !m.blank && (d.r.ward_poison > 0 || d.r.ward_discard > 0) { return true }
        // (what puts the price on all the others is worth the last points too, where nothing on the table can take what is left)
        let floor = if self.no_end == Some(p) && d.r.lend_ward_life.is_some() && !m.blank && !self.may_punish(p) { 1 } else { 10 };
        own + lent > 0 && (life - bite - own - lent < floor || lent > 0 && (m.blank || d.r.lend_ward_life.is_none()))
    }
    /// The life p loses to triggers when it aims at this (Thunderbreak Regent: 3 for each of its controller's Dragons), or may lose when it
    /// is gone (`last_shot`).
    pub(crate) fn bite(&self, i: usize, p: u8) -> i32 {
        let q = self.bf[i].ctrl;
        if q == p { return 0 }
        self.bf.iter().filter(|m| m.ctrl == q && !m.blank).flat_map(|m| self.def(m.card).r.trig.iter().filter(|t| t.on == Ev::Targeted).map(move |t| (m, t))).map(|(m, t)| match t.fx.first() {
            Some(Fx::Damage { n, to: Sel::ThatPlayer, .. } | Fx::LoseLife { n, who: Sel::ThatPlayer }) if self.fits_at(&t.f, i, q, m.id) => self.num(n, &self.ctx(q, self.view(i))).max(0),
            _ => 0,
        }).sum::<i32>() + self.last_shot(i) + if self.any.arms && !self.bf[i].blank { self.def(self.bf[i].card).r.aim_life } else { 0 }
    }
    /// Electro, Assaulting Battery: as he leaves, all the mana of his controller may become damage.
    fn last_shot(&self, i: usize) -> i32 {
        let m = &self.bf[i];
        let shot = !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Leave && t.f.0.iter().any(|f| f.this) && t.fx.iter().any(|x| matches!(x, Fx::PayX)));
        if shot { self.mana_available(m.ctrl) } else { 0 }
    }
    /// Within p's loop without end the order in which it takes things: first what costs no life, then what makes the others cost it
    /// (a ward for all first: that is only paid with life to spare, see `dear`), then lands, and at the very end
    /// what is better left alone until then (`armed`). What Reality Acid enchants isn't touched (None): it goes anyway, and the Acid would be lost with it.
    pub(crate) fn in_turn(&self, i: usize, p: u8) -> Option<f32> {
        if self.no_end != Some(p) || self.is_human(p) { return Some(if self.copying && !self.is_human(p) { self.armed(i, p).min(0.0) } else { 0.0 }) }
        if self.acid_on(i, p) { return None }
        let (m, r) = (&self.bf[i], &self.def(self.bf[i].card).r);
        let puts_price = !m.blank && (r.lend_ward_life.is_some() || r.trig.iter().any(|t| t.on == Ev::Targeted));
        let armed = self.armed(i, p);
        if armed < 0.0 { return if self.work_left(p) { None } else { Some(armed) } }
        if m.types & LAND != 0 { return Some(-100.0) }
        Some(if self.bite(i, p) + self.lent_ward(i) + if m.blank { 0 } else { r.ward_life } == 0 { 500.0 } else if puts_price { if r.lend_ward_life.is_some() { 300.0 } else { 250.0 } } else { 0.0 } + armed)
    }
    /// ... and before the others what its controller could use against the loop in answer to each round (Goblin Bombardment).
    /// Negative: it answers only its own end, so that comes last. It would sweep the board (Nevinyrral's Disk), destroy one of p's
    /// permanents with its own sacrifice (Voracious Varmint; not without the mana for it), or deal damage with all the mana that is left
    /// (Electro: a little sooner, when that mana is gone).
    pub(crate) fn armed(&self, i: usize, p: u8) -> f32 {
        let m = &self.bf[i];
        if m.blank { return 0.0 }
        let d = self.def(m.card);
        let mut v = if self.last_shot(i) > 0 { LATE } else { 0.0f32 };
        let mut add = |x: f32| v = if v < 0.0 || x < 0.0 { v.min(x) } else { v.max(x) };
        for (k, a) in d.r.act.iter().enumerate().filter(|(_, a)| a.zone == Zone::Battlefield && !(a.tap && m.tapped)) {
            let all = a.fx.iter().flat_map(|x| match x { Fx::Choose { of, .. } => of.iter().flatten().collect::<Vec<_>>(), x => vec![x] });
            for x in all {
                match x {
                    Fx::Remove { to: Sel::Each(_), .. } | Fx::Damage { to: Sel::Each(_), .. } => add(2.0 * LAST),
                    Fx::Remove { to: Sel::Target(_), .. } | Fx::Damage { to: Sel::Target(_) | Sel::AnyTarget, .. } if a.sac => {
                        let hits = |j: usize| self.bf[j].ctrl == p && match x {
                            Fx::Remove { to: Sel::Target(f), .. } => self.fits_at(f, j, m.ctrl, m.id),
                            Fx::Damage { to, n, .. } => self.bf[j].types & CREATURE != 0 && self.num(n, &self.ctx(m.ctrl, self.view(i))) >= self.bf[j].t && match to { Sel::Target(f) => self.fits_at(f, j, m.ctrl, m.id), _ => true },
                            _ => false,
                        };
                        if (0..self.bf.len()).any(hits) && self.legal(m.ctrl, Action::Ability(m.id, k as u8, 0)) { add(LAST) }
                    }
                    Fx::Remove { to: Sel::Target(_), .. } | Fx::Damage { to: Sel::Target(_) | Sel::AnyTarget, .. } => add(200.0),
                    _ => {}
                }
            }
        }
        // (or drains with each creature that goes: Boggart Mischief; or brings it back to go once more: Meathook Massacre II)
        if d.r.trig.iter().filter(|t| matches!(t.on, Ev::Die | Ev::Leave)).any(|t| Self::drains(t) || t.fx.iter().any(|x| matches!(x, Fx::Tithe { .. }))) { add(200.0) }
        v
    }
    /// A trigger that costs opponents life.
    fn drains(t: &Trig) -> bool { t.fx.iter().any(|x| matches!(x, Fx::LoseLife { who: Sel::Opps, .. } | Fx::Damage { to: Sel::Opps | Sel::AnyTarget, .. } | Fx::Drain { .. } | Fx::DrainOne { .. } | Fx::HitPlayer { .. })) }
    /// Does it cost p life if this is sacrificed (Zulaport Cutthroat sees each creature of its controller that dies, Blood Artist everybody's)?
    /// Or it comes back to do more harm (Meathook Massacre II returns Sidisi, who exploits Gray Merchant of Asphodel).
    pub(crate) fn costly_end(&self, i: usize, p: u8) -> bool {
        let v = self.view(i);
        self.bf.iter().filter(|m| m.ctrl != p && !m.blank).any(|m| self.def(m.card).r.trig.iter().any(|t| matches!(t.on, Ev::Die | Ev::Leave) && (Self::drains(t) || t.fx.iter().any(|x| matches!(x, Fx::Tithe { .. }))) && self.fits(&t.f, &v, m.ctrl, m.id)))
            || !self.bf[i].blank && self.def(v.card).r.trig.iter().any(|t| t.on == Ev::DieSelf && (Self::drains(t) || t.fx.iter().any(|x| matches!(x, Fx::PayRedDamage))))
    }
    /// Could an opponent of p's answer a round with damage of its own accord? (Goblin Bombardment; Yawgmoth beside Zulaport Cutthroat.)
    /// No trial of a round sees that.
    fn may_sting(&self, p: u8) -> bool {
        self.opps(p).into_iter().any(|q| {
            let theirs = || self.bf.iter().filter(move |m| m.ctrl == q && !m.blank).map(|m| self.def(m.card));
            let stings = |x: &Fx| matches!(x, Fx::Damage { to: Sel::AnyTarget | Sel::Opps | Sel::LowOpp, .. } | Fx::LoseLife { who: Sel::Opps | Sel::LowOpp, .. } | Fx::Drain { .. });
            theirs().any(|d| d.r.act.iter().any(|a| a.fx.iter().any(stings)))
                || theirs().any(|d| d.r.act.iter().any(|a| a.sac_f.is_some())) && theirs().any(|d| d.r.trig.iter().any(|t| t.on == Ev::Die && Self::drains(t)))
        })
    }
    /// ... or with a trigger, as creatures die or leave, or p aims at something or draws?
    fn may_punish(&self, p: u8) -> bool {
        self.may_sting(p) || self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.trig.iter().any(|t| Self::drains(t) || t.on == Ev::Targeted || t.fx.iter().any(|x| matches!(x, Fx::LoseLife { who: Sel::ThatPlayer, .. } | Fx::Damage { to: Sel::ThatPlayer, .. } | Fx::PayX))))
    }
    /// Can p's loop still take something else than such a sweeper?
    pub(crate) fn work_left(&self, p: u8) -> bool {
        let theirs: Vec<usize> = (0..self.bf.len()).filter(|&j| self.bf[j].ctrl != p && self.targetable(j, p) && !self.dear(j, p) && !self.acid_on(j, p) && self.armed(j, p) >= 0.0
            // (Detention Sphere leaves alone what p has as well)
            && !self.bf.iter().any(|m| m.ctrl == p && m.card == self.bf[j].card)).collect();
        !theirs.is_empty() && self.bf.iter().any(|m| m.ctrl == p && (m.exiled.is_empty() || self.exiles_for_good(m.card)) && self.can_take(m.id, p, &theirs))
    }
    /// Roughly what leaving and returning is worth for a permanent, to its controller.
    pub fn flick_gain(&self, i: usize) -> f32 {
        let m = &self.bf[i];
        let real = m.real();
        let r = self.def(real);
        if r.token || m.copy || m.myriad || self.bars(r) { return -9.0 }
        let p = m.ctrl;
        let w = self.weights(p);
        let creature = m.types & CREATURE != 0;
        let mut v = 0.0;
        if m.turned {
            // face down: its front comes back, if that is a permanent
            v += if r.types & PERMANENT == 0 { -3.0 } else if r.types & LAND != 0 { 1.0 } else { 1.0 + 0.8 * r.mv as f32 };
        }
        let more = 1.0 + self.enter_rules(&View { card: real, types: r.types, subs: r.subs, ..self.view(i) }).0[p as usize] as f32;
        for t in &r.r.trig {
            if t.on == Ev::EnterSelf { v += more * self.fx_worth(p, m.id, &t.fx, &w) }
            if t.on == Ev::Leave && !m.blank && t.f.0.iter().any(|f| f.this) { v += self.fx_worth(p, m.id, &t.fx, &w) }
        }
        if r.r.clone.is_some() { v += 0.6 }
        if m.hidden.is_some() && r.r.hidden_to_hand { v += 1.5 }
        // untapped again
        if m.tapped {
            v += 0.4 * self.mana_of(r) as f32;
            if creature { v += 0.3 + 0.1 * m.t as f32 }
        }
        if creature && self.attack_ahead() && self.can_attack(m) { v -= 0.35 * m.p as f32 }
        v += if m.counters < 0 { 1.5 } else { -1.2 * m.counters as f32 };
        if m.types & PLANESWALKER != 0 { v += 0.4 * (r.r.loyalty - m.charge) as f32 }
        if r.r.charges.is_some() && m.charge == 0 { v += 1.0 }
        if m.stun > 0 { v += 1.0 }
        if m.blank || m.goaded != 0 || m.detained.is_some() || m.stays && r.r.clone.is_none() { v += 2.5 }
        // it would go at the end step (warp, encore)
        if m.until.is_some() { v += 1.3 * m.p as f32 + 0.4 * m.t as f32 }
        for a in self.bf.iter().filter(|a| a.attached == m.id) {
            let Some(q) = &self.def(a.card).r.equip else { continue };
            if q.doom && a.ctrl != p { v += 0.6 * self.perm_value(i) } else if a.ctrl == p { v -= if q.aura.is_some() { 1.5 } else { 0.4 } }
        }
        // what it holds goes back to its owner (not in a loop without end)
        if self.no_end == Some(p) && m.owed.len() + m.exiled.len() > 0 {
            if self.regrasps(i).is_some_and(|g| { v += g; true }) || self.exiles_for_good(real) || !m.owed.is_empty() { return v }
        }
        for &(card, q) in &m.exiled { v -= (w[q as usize] + 0.15) * self.card_worth(card) }
        for &(q, _, n) in &m.owed { v -= (w[q as usize] + 0.15) * 1.6 * n as f32 }
        if r.r.equip.as_ref().is_some_and(|q| q.doom) {
            // its victim goes now
            let best = self.pick_aura_target(p, r.r.equip.as_ref().unwrap(), m.id).map_or(0.0, |j| (w[self.bf[j].ctrl as usize] + 0.15) * self.perm_value(j));
            if let Some(j) = self.idx(m.attached) { v += 0.4 * (w[self.bf[j].ctrl as usize] + 0.15) * self.perm_value(j) + 0.5 * best }
        } else if m.attached != 0 { v -= 0.4 }
        v
    }
    /// "When it enters, exile" and "when it leaves, return" are two abilities: if it leaves before the first resolves, the second does nothing.
    pub(super) fn exiles_for_good(&self, card: CardId) -> bool { self.def(card).r.trig.iter().any(|t| t.fx.iter().any(|x| matches!(x, Fx::ExileNamesakes { .. }))) }
    /// Grasp of Fate gives back the cards it holds, but not tokens, nor commanders (they are in the command zone): what one more flicker gains, if anything.
    fn regrasps(&self, i: usize) -> Option<f32> {
        let m = &self.bf[i];
        let f = self.def(m.real()).r.trig.iter().filter(|t| t.on == Ev::EnterSelf).flat_map(|t| &t.fx).find_map(|x| match x {
            Fx::EachOpp { fx } => match fx.first() { Some(Fx::Remove { how: How::ExileUntil, to: Sel::Defending(f) }) => Some(f), _ => None },
            _ => None,
        })?;
        let w = self.weights(m.ctrl);
        let mut v = 0.0;
        for q in self.opps(m.ctrl) {
            let share = w[q as usize] + 0.15;
            let all = || (0..self.bf.len()).filter(|&j| self.bf[j].ctrl == q && self.targetable(j, m.ctrl) && self.fits_at(f, j, m.ctrl, m.id) && !self.is_doomed(j));
            if all().any(|j| self.stays_away(j)) { v += 2.0 }
            let held = m.exiled.iter().filter(|x| x.1 == q).map(|x| self.card_worth(x.0)).fold(0.0, f32::max);
            let best = all().map(|j| self.perm_value(j)).fold(0.0, f32::max);
            if best > held + 0.5 { v += share * (best - held) }
        }
        (v > 0.0).then_some(v)
    }
    /// "Exile it until this leaves" takes it off the battlefield for good: a token, or a commander.
    pub(crate) fn stays_away(&self, i: usize) -> bool {
        let m = &self.bf[i];
        self.def(m.real()).token || m.copy || m.myriad || self.is_commander(m)
    }
    /// A card as a permanent.
    pub(crate) fn card_worth(&self, card: CardId) -> f32 {
        let d = self.def(card);
        1.6 * self.mana_of(d) as f32 + d.engine + if d.types & CREATURE != 0 { 1.2 * d.p as f32 + 0.4 * d.t as f32 } else { 0.0 }
    }
    /// Roughly what these effects are worth to p now.
    pub(crate) fn fx_worth(&self, p: u8, src: u32, fxs: &'static [Fx], w: &[f32; 4]) -> f32 {
        let c = self.ctx(p, self.idx(src).map_or_else(|| self.card_view(self.deck(p).commander, p), |i| self.view(i)));
        let best = |f: &Filter, that: Option<u8>| (0..self.bf.len()).filter(|&i| self.bf[i].ctrl != p && that.map_or(true, |q| self.bf[i].ctrl == q) && self.targetable(i, p) && self.fits_at(f, i, p, src) && !self.dear(i, p))
            .map(|i| (w[self.bf[i].ctrl as usize] + 0.15) * self.perm_value(i)).fold(0.0, f32::max);
        let left = self.pl[p as usize].library.len();
        fxs.iter().map(|fx| match fx {
            Fx::Draw { n, who: Sel::You } => if left > KEEP { 1.7 * self.num(n, &c).max(0) as f32 } else { -30.0 },
            Fx::Token { n, .. } => 1.4 * self.num(n, &c) as f32,
            Fx::Tutor { gy: false, f, .. } => if self.pl[p as usize].library.iter().any(|&k| self.fits(f, &self.card_view(k, p), p, 0)) { 2.6 } else { 0.0 },
            Fx::Search { .. } => 2.0,
            Fx::UntapLands { n } => 0.5 * self.bf.iter().filter(|m| m.ctrl == p && m.tapped && m.types & LAND != 0).count().min(if let Num::Lit(n) = n { *n as usize } else { 6 }) as f32,
            Fx::Remove { to: Sel::Target(f), .. } | Fx::ExileNamesakes { f } => best(f, None),
            Fx::Aim { f, fx, .. } if matches!(fx.first(), Some(Fx::Remove { .. })) => best(f, None),
            Fx::EachOpp { fx } => match fx.first() { Some(Fx::Remove { to: Sel::Defending(f), .. }) => self.opps(p).into_iter().map(|q| best(f, Some(q))).sum(), _ => 1.0 },
            Fx::Choose { of, .. } if of.is_empty() => 0.0,
            Fx::Choose { of, .. } => of.iter().map(|o| self.fx_worth(p, src, o, w)).fold(0.0, f32::max),
            Fx::Raise { f, to: To::Battlefield } => self.pl[p as usize].gy.iter().filter(|&&k| self.fits(f, &self.card_view(k, p), p, 0)).map(|&k| 0.8 + self.card_worth(k)).fold(0.0, f32::max),
            Fx::Deploy { .. } => 1.0,
            Fx::ManifestDread { n } => 3.0 * self.num(n, &c) as f32,
            Fx::HideBest { .. } => if left > KEEP { 0.8 } else { -30.0 },
            Fx::Levy { .. } => 0.8,
            Fx::Detain { to: Sel::Each(f) } => 0.3 * self.count(f, p, src) as f32,
            Fx::Detain { to: Sel::Target(f) } => 0.3 * best(f, None),
            Fx::Life { .. } => 0.3,
            Fx::Scry { .. } | Fx::OweToken { .. } => 0.2,
            Fx::ExileGraveyardCard => 0.2,
            _ => 0.8,
        }).sum()
    }
    /// For `own`: opponents' levies and Auras that will take a permanent, cards that come back, a loop without end.
    pub(crate) fn flicker_worth(&self, p: u8) -> f32 {
        let mut v = 0.6 * self.pl[p as usize].levy.min(16) as f32;
        if self.pl[p as usize].spinning { v += 40.0 }
        // a deck that draws without end could draw too much
        if !self.deck(p).combos.is_empty() { let l = self.pl[p as usize].library.len() as i32; v -= (3 * (12 - l).max(0) + 12 * (3 - l).max(0)) as f32 }
        for a in self.bf.iter().filter(|a| a.attached != 0 && a.ctrl != p && self.def(a.card).r.equip.as_ref().is_some_and(|q| q.doom)) {
            if let Some(i) = self.idx(a.attached).filter(|&i| self.bf[i].ctrl == p) { v -= 0.6 * self.perm_value(i) }
        }
        for x in &self.comeback { if x.2 == p { v += 0.5 + self.card_worth(x.0) } }
        v
    }
    /// An instant that flickers saves a permanent from what is aimed at it.
    pub(super) fn flicker_away(&mut self, id: u32) -> bool {
        let Some(i) = self.idx(id) else { return false };
        let q = self.bf[i].ctrl;
        if self.sweeping || self.perm_value(i) < 5.0 || self.def(self.bf[i].real()).token || self.bf[i].copy || !self.targetable(i, q) { return false }
        let v = self.view(i);
        let h = &self.pl[q as usize].hand;
        let k = (0..h.len()).filter(|&k| self.def(h[k]).types & INSTANT != 0 && self.def(h[k]).r.spell.iter().any(|x| matches!(x, Fx::Flicker { f, .. } if self.fits(f, &v, q, 0))))
            .filter(|&k| self.legal(q, Action::Cast(From::Hand(k), 0))).min_by_key(|&k| self.def(h[k]).mv);
        k.is_some_and(|k| self.flick_out(q, k, id))
    }
    /// Card k in q's hand flickers this permanent.
    pub(super) fn flick_out(&mut self, q: u8, k: usize, id: u32) -> bool {
        let Some(i) = self.idx(id) else { return false };
        // Ghostly Flicker takes something else as well
        let two = self.def(self.pl[q as usize].hand[k]).r.spell.iter().any(|x| matches!(x, Fx::Flicker { n: 2, .. }));
        let mut only = vec![id];
        if two {
            let more = (0..self.bf.len()).filter(|&j| j != i && self.bf[j].ctrl == q && self.targetable(j, q) && self.bf[j].types & (LAND | ARTIFACT | CREATURE) != 0).max_by(|&a, &b| self.flick_gain(a).total_cmp(&self.flick_gain(b)));
            let Some(j) = more else { return false };
            only.push(self.bf[j].id);
        }
        say!(self, "  {} responds:", self.name(q));
        // Eerie Interlude takes any number: this one, and whatever else gains by it
        let any = self.def(self.pl[q as usize].hand[k]).r.spell.iter().any(|x| matches!(x, Fx::Flicker { n: 10.., .. }));
        if any { self.flick_saves = Some(id) } else { self.flick_only = Some(only) }
        self.act(q, Action::Cast(From::Hand(k), 0));
        (self.flick_only, self.flick_saves) = (None, None);
        true
    }
    /// Eerie Interlude in response to a sweeper: every creature that would go steps aside.
    pub(super) fn step_aside(&mut self, q: u8, ids: &[u32]) {
        let mine = self.aside_of(q, ids);
        if mine.iter().map(|&x| self.perm_value(self.idx(x).unwrap())).sum::<f32>() < 6.0 { return }
        let h = &self.pl[q as usize].hand;
        let k = (0..h.len()).find(|&k| self.def(h[k]).r.spell.iter().any(|x| matches!(x, Fx::Flicker { later: true, .. })) && self.legal(q, Action::Cast(From::Hand(k), 0)));
        if let Some(k) = k { self.aside(q, k, ids) }
    }
    fn aside_of(&self, q: u8, ids: &[u32]) -> Vec<u32> {
        ids.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0 && self.bf[i].kw & INDESTRUCTIBLE == 0
            && self.targetable(i, q) && !self.def(self.bf[i].real()).token && !self.bf[i].copy)).collect()
    }
    /// Card k in q's hand is Eerie Interlude.
    pub(super) fn aside(&mut self, q: u8, k: usize, ids: &[u32]) {
        let mine = self.aside_of(q, ids);
        say!(self, "  {} responds:", self.name(q));
        let card = self.pl[q as usize].hand[k];
        let cost = self.spell_cost(q, card, From::Hand(k), 0);
        let v = self.card_view(card, q);
        // --- axonil
        self.unpaid = true;
        self.pay(q, &cost, Some(&v), 0);
        if self.dead_of_barbs(q) { return }
        let unpaid = self.unpaid;
        self.pl[q as usize].hand.remove(k);
        self.to_gy(q, card);
        say!(self, "  cast {} for {}", self.def(card).name, cost.mv());
        self.say_burnt(q);
        self.stack.push(OnStack { card, ctrl: q, x: 0, mv: v.mv, target: None, warned: false });
        let stopped = self.countered(q, card, 0);
        self.on_cast(v, q, 0, unpaid);
        self.stack.pop();
        if stopped {
            self.countered_by = None;
            // (exiled from the stack, not put into the graveyard)
            if self.caught(card, q) { let gy = &mut self.pl[q as usize].gy; if let Some(k) = gy.iter().rposition(|&x| x == card) { gy.remove(k); } }
            return
        }
        self.flicker(&mine, q, false, true);
        self.refresh();
    }

    // ---- triggers
    /// How often more each player's permanents trigger because of this permanent entering, and whose don't trigger at all.
    pub(super) fn enter_rules(&self, it: &View) -> ([i32; 4], u8) {
        let (mut more, mut mute) = ([0; 4], 0u8);
        for m in self.rare(ENTERS) {
            let r = &self.def(m.card).r;
            if r.enter_double.as_ref().is_some_and(|f| self.fits(f, it, m.ctrl, m.id)) { more[m.ctrl as usize] += 1 }
            if r.enter_mute { mute |= !(1 << m.ctrl) }
        }
        (more, mute)
    }
    /// "Exiled from the battlefield", "leaves without dying": these went together.
    pub(super) fn emit_left(&mut self, gone: &[View], how: How) {
        if matches!(how, How::Destroy | How::Sacrifice) || gone.is_empty() { return }
        if matches!(how, How::Exile | How::ExileUntil) { for v in gone { if v.types & CREATURE != 0 { self.emit(Ev::ExiledFromField, *v, v.ctrl) } } }
        // --- late
        if self.any.tells { for v in gone { self.emit_n(Ev::Gone, *v, v.ctrl, match how { How::Exile | How::ExileUntil => 1, How::Bounce => 2, _ => 3 }) } }
        let bit = 1u128 << Ev::LeftAlive as u32;
        for i in 0..self.bf.len() {
            let (id, ctrl) = (self.bf[i].id, self.bf[i].ctrl);
            let d = self.def(self.bf[i].card);
            if d.trig_mask & bit == 0 || self.bf[i].blank { continue }
            for (k, t) in d.r.trig.iter().enumerate() {
                if t.on != Ev::LeftAlive { continue }
                if let Some(v) = gone.iter().find(|v| self.fits(&t.f, v, ctrl, id)) {
                    let src = self.view(i);
                    for _ in 0..1 + self.again_by(Ev::LeftAlive, v, &src, ctrl) { self.queue.push(Pending { src, ctrl, idx: k as u8, it: *v, that: v.ctrl, n: gone.len() as i32, x: 0 }) }
                }
            }
        }
    }
    /// Reality Acid left: the permanent it enchanted is sacrificed.
    pub(super) fn doom(&mut self) {
        for id in std::mem::take(&mut self.doomed) {
            let Some(i) = self.idx(id) else { continue };
            if !self.sacrificable(i) { say!(self, "    {} can't be sacrificed", self.def(self.bf[i].card).name); continue }
            say!(self, "    {} sacrifices {}", self.name(self.bf[i].ctrl), self.def(self.bf[i].card).name);
            self.leave(i, How::Sacrifice);
            self.refresh();
        }
    }
    /// Within a loop without end that can wait: not if what goes takes an Aura of this kind with it.
    pub(super) fn doom_waits(&self) -> bool {
        let Some(p) = self.no_end.filter(|_| self.depth == 0) else { return false };
        let acids = |g: &Game| g.bf.iter().filter(|m| m.ctrl == p && self.def(m.card).r.equip.as_ref().is_some_and(|q| q.doom)).count();
        let had = acids(self);
        had > 0 && { let mut g = self.probe(); g.settle(); acids(&g) < had }
    }
    /// It is about to be sacrificed, or an Aura on it will see to that.
    pub(crate) fn is_doomed(&self, i: usize) -> bool {
        let id = self.bf[i].id;
        self.sacrificable(i) && (self.doomed.contains(&id) || self.bf.iter().any(|a| a.attached == id && self.def(a.card).r.equip.as_ref().is_some_and(|q| q.doom)))
    }
    /// A permanent of p's with an ability that copies a trigger, ready to be used (its mana aside).
    fn trigger_copier(&self, p: u8) -> Option<(u32, usize)> {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && m.detained.is_none()).find_map(|m| {
            let (k, a) = self.def(m.card).r.act.iter().enumerate().find(|(k, a)| matches!(a.fx.first(), Some(Fx::CopyTrigger)) && !(a.tap && m.tapped) && !(a.once && m.used >> (16 + k) & 1 == 1))?;
            (m.charge >= a.charge && self.copies_it(m)).then_some((m.id, k))
        })
    }
    fn can_copy(&self, p: u8) -> Option<(u32, usize)> {
        self.trigger_copier(p).filter(|&(id, k)| self.legal(p, Action::Ability(id, k as u8, self.idx(id).is_some_and(|i| self.def(self.bf[i].card).r.act[k].cost.x > 0) as i32)))
    }
    /// The flicker of any number of permanents among these effects.
    fn mass_flicker(fxs: &'static [Fx]) -> Option<(&'static Filter, bool)> {
        fxs.iter().find_map(|x| match x { Fx::Flicker { f, n, under_you, later: false, .. } if *n > 9 => Some((f, *under_you)), _ => None })
    }
    /// A creature that flickers any number of permanents as it connects can attack.
    fn flicker_attacker(&self, p: u8) -> bool {
        self.active == p && self.bf.iter().any(|m| m.ctrl == p && self.can_attack(m) && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::HitSelf && Self::mass_flicker(&t.fx).is_some()))
    }
    /// A card that copies triggers, with the attacker whose trigger it is for ready: it is judged together with the attack.
    pub(crate) fn starts_loop(&self, p: u8, c: CardId) -> bool {
        self.def(c).r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::CopyTrigger))) && self.trigger_copier(p).is_none() && self.flicker_attacker(p)
    }
    /// p's trigger is about to resolve: copy it?
    pub(super) fn copy_trigger_window(&mut self, q: &Pending, fxs: &'static [Fx]) {
        let p = q.ctrl;
        // --- names2
        self.named.about = Some(q.src);
        // (a loop resolves hundreds of triggers: whether the copy could be paid for isn't asked for each)
        if self.copying || self.split_second() { return }
        let ready = self.trigger_copier(p).is_some() && self.can_copy(p).is_some();
        // --- names3 (or a card in hand that does it once)
        let half = !ready && self.any.named && self.depth == 0 && self.half_copier(p).is_some();
        if !ready && !half { return }
        if let Some((f, under_you)) = Self::mass_flicker(fxs).filter(|_| ready) {
            // the person starts the loop, then it runs by itself
            if self.is_human(p) && !self.choose_may(p, "Copy this trigger, again and again while it gains something?", Some(q.src.card), |_| true) { return }
            let was = self.runs_itself(p, true);
            self.flicker_loop(q, fxs, f, under_you);
            self.runs_itself(p, was);
            return;
        }
        if self.depth > 0 || self.playout || fxs.is_empty() { return }
        // the mana is for the attack
        if !self.is_human(p) && self.attack_ahead() && self.flicker_attacker(p) { return }
        let ctx = || Ctx { ctrl: p, src: q.src, it: q.it, that: q.that, x: q.x, n: q.n, used: vec![], counting: false };
        let v = |s: &Game| [false, true].map(|twice| {
            let w = s.weights(p);
            let mut g = s.probe();
            g.copying = true;
            if twice { g.use_copier(p); for _ in 0..std::mem::take(&mut g.named.third.copies).max(1) { let mut c = ctx(); g.run(fxs, &mut c); g.settle() } }
            let mut c = ctx();
            g.run(fxs, &mut c);
            g.settle();
            g.score(p, &w) + if g.active == p && !g.over { g.prospects(p) } else { 0.0 }
        });
        let by = self.trigger_copier(p).and_then(|x| self.idx(x.0)).map(|i| self.bf[i].card);
        if !self.choose_may(p, "Copy this trigger?", if self.is_human(p) { Some(q.src.card) } else { by }, |g| { let v = v(g); v[1] >= v[0] + if half { 1.5 } else { 0.1 } }) { return }
        self.use_copier(p);
        let rest = std::mem::take(&mut self.queue);
        self.copying = true;
        let times = std::mem::take(&mut self.named.third.copies).max(1);
        for _ in 0..times {
            let mut c = ctx();
            self.run(fxs, &mut c);
            self.settle();
            if self.over { break }
        }
        (self.copying, self.owing) = (false, 0);
        self.queue = rest;
    }
    /// What such an ability costs besides mana.
    fn wear_copier(&mut self, p: u8, i: usize, k: usize, a: &'static Act, v: View) {
        self.bf[i].tapped |= a.tap;
        if a.once { self.bf[i].used |= 1 << (16 + k) }
        self.bf[i].charge -= a.charge;
        // --- named7 (Kirol: two creatures)
        if let Some(f) = &a.tap_f { let n = self.num(&f.n, &self.ctx(p, v)) as usize; self.tap_for(p, f, n, v.card) }
    }
    fn use_copier(&mut self, p: u8) {
        let Some((id, k)) = self.can_copy(p) else { if let Some(a) = self.half_copier(p) { let was = std::mem::replace(&mut self.copying, true); self.act(p, a); self.copying = was } return };
        let i = self.idx(id).unwrap();
        let v = self.view(i);
        let a = &self.def(v.card).r.act[k];
        // --- named3 (Gogo: X times)
        let x = if a.cost.x > 0 { self.copies_paid(p, id, k as u8) } else { 0 };
        self.named.third.copies = x;
        self.pay(p, &self.act_cost(p, a, v, x), Some(&v), id);
        let i = self.idx(id).unwrap();
        self.wear_copier(p, i, k, a, v);
        say!(self, "    {} copies the trigger", self.def(v.card).name);
    }

    /// The trigger of combat damage to q, without the combat before it.
    #[cfg(test)]
    pub fn connects(&mut self, id: u32, q: u8) {
        let v = self.view(self.idx(id).unwrap());
        self.phase = Phase::Combat;
        self.emit_n(Ev::HitSelf, v, q, v.p);
        self.settle();
    }

    // ---- the loop
    /// Brago's trigger waits to resolve and is copied, each time from the original. A copy resolves first and flickers what copies it (a new
    /// object, untapped) with everything else that gains: as long as that also makes {2}, there is no end to it.
    fn flicker_loop(&mut self, q: &Pending, fxs: &'static [Fx], f: &'static Filter, under_you: bool) {
        let p = q.ctrl;
        let limit = if self.depth > 0 { 2 } else if self.playout { 12 } else { ROUNDS };
        // a copy has as many targets as the original
        let targets: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.targetable(i, p) && self.fits_at(f, i, p, q.src.id)).map(|i| self.bf[i].id).collect();
        let rest = std::mem::take(&mut self.queue);
        self.copying = true;
        let (mut endless, mut before, mut stale, mut steady, mut spare) = (false, -1, 0, 0, 0);
        let (mut theirs, mut shrank, mut bled) = (usize::MAX, 0, 0);
        for round in 0..SWEEP {
            // (rounds that still take something from an opponent don't count)
            if round - shrank >= limit { break }
            if self.over || !self.pl[p as usize].alive { break }
            let Some((copier, _)) = self.can_copy(p) else { break };
            if round == 0 && self.answered(p, copier) { if self.can_copy(p).is_none() { break } else { continue } }
            let Some(set) = self.loop_set(p, f, q.src.id, copier, targets.len(), under_you) else { break };
            // is one more round worth its mana?
            if !endless && self.depth == 0 && !self.playout {
                let w = self.weights(p);
                let v = [0, 1].map(|n| {
                    let mut g = self.probe();
                    if n == 1 {
                        let have = g.loop_round(p, &set, copier, under_you);
                        let next = g.can_copy(p).is_some();
                        // (lands may pay for the first round, and what that makes for all the others)
                        g.pl[p as usize].spinning = next && (have >= self.wealth(p) || {
                            let mut h = g.probe();
                            let set = h.can_copy(p).and_then(|(c, _)| Some((c, h.loop_set(p, f, q.src.id, c, targets.len(), under_you)?)));
                            set.is_some_and(|(c, set)| h.loop_round(p, &set, c, under_you) >= have && h.can_copy(p).is_some())
                        });
                    }
                    g.flick_only = Some(targets.clone());
                    let mut c = g.ctx(p, q.src);
                    g.run(fxs, &mut c);
                    g.flick_only = None;
                    g.settle();
                    g.score(p, &w) + if g.over { 0.0 } else { g.prospects(p) }
                });
                if v[1] < v[0] + 0.3 { break }
            }
            // who draws for every creature that leaves goes home first, or the library is empty before the boards are
            let home = if endless { self.goes_home(p, f, q.src.id) } else { None };
            let set = match home {
                Some((_, by)) => { let mut s = self.loop_core(p, &set, copier); if !s.contains(&by) { s.push(by) } s }
                None => set,
            };
            self.send_home = home.map(|x| x.0);
            let (left, points) = (self.pl[p as usize].library.len(), self.pl[p as usize].life);
            let was = if self.depth == 0 { let w = self.weights(p); self.score(p, &w) } else { 0.0 };
            let have = self.loop_round(p, &set, copier, under_you);
            self.send_home = None;
            if self.over { break }
            // as much mana as a round before, twice in a row (a manifested land that comes back face up pays only once), and the copier is ready
            // again: this never has to stop. (With mana to spare the pilot has spent some, that proves nothing.)
            if have >= before { steady += 1 } else if spare == 0 { (steady, endless) = (0, false) }
            if !endless && round > 0 && (steady > 2 || self.depth > 0 && have >= before) && self.trigger_copier(p).is_some() {
                endless = true;
                if self.depth > 0 { self.pl[p as usize].spinning = true; break }
                let name = self.deck(p).combos.iter().map(|&k| &self.db.combos[k]).find(|k| k.triggered && k.need.iter().all(|n| self.piece(p, n).0 >= 1.0)).map_or("a flicker loop", |k| k.name.as_str());
                say!(self, "  combo: {name}");
                (self.no_end, self.endless_from) = (Some(p), self.next_id);
            }
            before = have;
            if endless {
                spare = self.spare_mana(p, &set);
                // no mana to spare yet: lands and Treasures may pay for what changes that
                if self.depth == 0 && (spare == 0 || !self.pl[p as usize].flash) && self.loop_grows(p) { (before, stale) = (-1, 0) }
                if spare != 0 { self.loop_mana(p, spare); self.loop_casts(p) }
                let w = self.weights(p);
                // (an opponent's board that shrinks: go on until nothing is left)
                let (had, now) = (theirs, self.opp_board(p));
                theirs = now;
                if now < had { shrank = round }
                // with mana to spare every card counts: some can be cast at once
                if now >= had && self.score(p, &w) < was + 0.25 && (spare == 0 || self.pl[p as usize].library.len() == left) { stale += 1 } else { stale = 0 }
                if stale >= 4 { break }
                // (what opponents answer each round with costs life as well: not to the last point. What triggers by itself is seen in
                // the trial of the next round: `loop_set`)
                let life = self.pl[p as usize].life;
                bled = if life < points { bled + 1 } else { 0 };
                if self.depth == 0 && bled > 1 && life <= points - life && self.may_sting(p) { break }
            }
        }
        if endless && self.depth == 0 { self.loop_counters(p) }
        (self.copying, self.owing) = (false, 0);
        self.no_end = None;
        // (Reality Acid's victims that had to wait, so that nothing that dies takes the Acid with it)
        if !self.over { self.doom() }
        // whatever is left of the original's targets: those that haven't left
        self.flick_only = Some(targets.into_iter().filter(|&id| self.idx(id).is_some()).collect());
        let mut mine = std::mem::replace(&mut self.queue, rest);
        mine.append(&mut self.queue);
        self.queue = mine;
    }
    /// Permanents that a loop can still take from opponents (Venser returns lands as well).
    fn opp_board(&self, p: u8) -> usize { (0..self.bf.len()).filter(|&i| self.bf[i].ctrl != p && !(self.doomed.contains(&self.bf[i].id) && self.sacrificable(i))).count() }
    /// Within a loop without end one mode is as good as all of them: first everything goes back to its owner's hand.
    pub(crate) fn sweeps(&self, of: &[Vec<Fx>], c: &Ctx) -> Option<usize> {
        let p = self.no_end.filter(|&p| p == c.ctrl && !self.is_human(p))?;
        of.iter().position(|m| matches!(m.first(), Some(Fx::Remove { how: How::Bounce, to: Sel::Target(f) }) if (0..self.bf.len()).any(|i| self.bf[i].ctrl != p && self.bf[i].types & LAND == 0 && self.targetable(i, p) && self.fits_at(f, i, p, c.src.id) && !self.dear(i, p))))
    }
    /// What one round takes along: what copies the trigger, what makes mana, and what gains by it.
    /// None: it would draw too many cards.
    fn loop_set(&self, p: u8, f: &Filter, src: u32, copier: u32, most: usize, under_you: bool) -> Option<Vec<u32>> {
        let mut all: Vec<(f32, u32)> = vec![];
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.ctrl != p || !self.targetable(i, p) || !self.fits_at(f, i, p, src) { continue }
            let d = self.def(m.real());
            if d.token || m.copy || m.myriad || self.bars(d) { continue }
            // (what holds others' cards would only give them back and take them again, but for a loop without end)
            if !m.exiled.is_empty() && !(self.no_end == Some(p) && (self.exiles_for_good(m.real()) || self.regrasps(i).is_some())) { continue }
            let gain = self.flick_gain(i);
            // (Dour Port-Mage and what makes face-down creatures draw as well, but that is seen below)
            let mana = d.r.mana.iter().any(|a| !a.sac) || d.r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(|x| matches!(x, Fx::UntapLands { .. })));
            // a creature that grows with each round stays, and what counts double must be there anyway
            let stays = d.r.trig.iter().any(|t| t.on == Ev::ExiledFromField) || d.r.enter_double.is_some();
            let v = if m.id == copier { 1000.0 } else if gain < -8.0 && !mana { continue } else if mana { 500.0 + gain } else if stays { continue } else { gain };
            // (a round has room for as many as the first: without an end to it, the boards come before cards)
            if v > 0.0 { all.push((if self.no_end.is_some() && v < 100.0 && self.has_prey(m.id) { v + 100.0 } else { v }, m.id)) }
        }
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut all: Vec<u32> = all.into_iter().map(|x| x.1).collect();
        if self.depth > 0 { all.truncate(most); return Some(all) }
        // not into an empty library: without what draws, then only what a trial shows to be safe
        let (left, had) = (self.pl[p as usize].library.len(), self.pl[p as usize].life);
        let theirs = |g: &Game| (0..g.bf.len()).filter(|&i| { let m = &g.bf[i]; m.ctrl != p && m.types & LAND == 0 && !(g.doomed.contains(&m.id) && g.sacrificable(i)) }).count();
        let (keep, there) = (self.leaves(p), theirs(self));
        // the cards a round draws, what it takes from opponents and the life after it (None: it can't be paid, or p dies)
        let round = |set: &[u32]| {
            let mut g = self.probe();
            let paid = g.loop_round(p, set, copier, under_you) >= 0;
            (paid && g.pl[p as usize].alive).then(|| (left.saturating_sub(g.pl[p as usize].library.len()), there.saturating_sub(theirs(&g)), g.pl[p as usize].life))
        };
        let safe = |n: usize| n == 0 || left >= keep + n;
        // what gives back what it holds (Grasp of Fate) waits until the others have nothing more to take
        let gives_back = |&x: &u32| self.idx(x).is_some_and(|i| !self.bf[i].exiled.is_empty() && !self.exiles_for_good(self.bf[i].card));
        if all.iter().any(gives_back) {
            let rest: Vec<u32> = all.iter().copied().filter(|x| !gives_back(x)).collect();
            if rest.iter().any(|&x| self.takes(x)) && round(&rest[..most.min(rest.len())]).is_some_and(|r| r.1 > 0) { all = rest }
        }
        let mut set = all[..most.min(all.len())].to_vec();
        // (somebody makes each card drawn cost life: not down to the last points. What a target costs is seen where it is chosen: `dear`)
        let calm = |life: i32| had >= 20 || life >= had.min(10);
        let fine = round(&set).filter(|r| safe(r.0));
        if fine.is_some_and(|r| calm(r.2)) { return Some(set) }
        let full = set;
        set = all.into_iter().filter(|&x| x == copier || !self.draws(self.idx(x).unwrap())).collect();
        let more = set.split_off(most.min(set.len()));
        if round(&set).is_some_and(|r| safe(r.0) && fine.is_none_or(|f| r.2 > f.2)) { return Some(set) }
        if fine.is_some() { return Some(full) }
        // (the draw may come from something else: Angel of Indemnity returns a cantrip, Dour Port-Mage sees creatures leave)
        let mut out = self.loop_core(p, &set, copier);
        let mut drawn = round(&out).map(|r| r.0);
        // what takes from opponents may cost cards, if it gets to the end of their boards
        let ends = |n: usize, took: usize| took > 0 && left >= FEW + n * there.div_ceil(took);
        set.extend(more);
        set.sort_by_key(|&x| !self.takes(x));
        if !drawn.is_some_and(safe) {
            // (the creatures that make the mana are what draws)
            let with = set.iter().copied().filter(|&x| self.takes(x) && !out.contains(&x) && out.len() < most).find_map(|x| {
                let s: Vec<u32> = out.iter().copied().chain([x]).collect();
                round(&s).filter(|r| ends(r.0, r.1)).map(|r| (s, r.0))
            });
            if let Some((s, n)) = with { (out, drawn) = (s, Some(n)) } else {
                out.retain(|&x| self.bf[self.idx(x).unwrap()].types & CREATURE == 0);
                drawn = round(&out).map(|r| r.0).filter(|&n| safe(n));
                if drawn.is_none() { return None }
            }
        }
        for x in set {
            if out.contains(&x) { continue }
            if out.len() >= most { break }
            out.push(x);
            let r = round(&out);
            let ok = r.is_some_and(|(n, took, _)| safe(n) || drawn.is_some_and(|d| n <= d) || self.takes(x) && ends(n, took));
            if ok { drawn = r.map(|r| r.0) } else { out.pop(); }
        }
        drawn.map(|_| out)
    }
    /// What pays for the next copy, and what makes it.
    fn loop_core(&self, p: u8, set: &[u32], copier: u32) -> Vec<u32> {
        set.iter().copied().filter(|&x| x == copier || self.idx(x).is_some_and(|i| {
            let d = self.def(self.bf[i].real());
            self.bf[i].ctrl == p && (d.r.mana.iter().any(|a| !a.sac) || d.r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(|x| matches!(x, Fx::UntapLands { .. } | Fx::Token { .. }))))
        })).collect()
    }
    /// Does it take permanents from opponents as it enters, or by leaving (Reality Acid)?
    fn takes(&self, id: u32) -> bool { self.preys(id, &|_| true) }
    /// ... and is there something left for it to take?
    fn has_prey(&self, id: u32) -> bool {
        let Some(p) = self.idx(id).map(|i| self.bf[i].ctrl) else { return false };
        let theirs: Vec<usize> = (0..self.bf.len()).filter(|&j| self.bf[j].ctrl != p && self.targetable(j, p) && !self.dear(j, p) && self.in_turn(j, p).is_some()).collect();
        self.can_take(id, p, &theirs)
    }
    /// Reality Acid gets nothing from what can't be sacrificed.
    fn can_take(&self, id: u32, p: u8, theirs: &[usize]) -> bool {
        let doom = self.idx(id).is_some_and(|i| self.def(self.bf[i].real()).r.equip.as_ref().is_some_and(|q| q.doom));
        if doom { theirs.iter().any(|&j| self.sacrificable(j)) } else { self.preys(id, &|f| theirs.iter().any(|&j| self.fits_at(f, j, p, id))) }
    }
    /// Is one of the filters for what it takes as it enters `ok`? Always for Reality Acid.
    fn preys(&self, id: u32, ok: &dyn Fn(&Filter) -> bool) -> bool {
        fn any(fxs: &[Fx], ok: &dyn Fn(&Filter) -> bool) -> bool {
            fxs.iter().any(|x| match x {
                Fx::Remove { to: Sel::Target(f) | Sel::Defending(f), .. } | Fx::ExileNamesakes { f } => ok(f),
                Fx::Aim { f, fx, .. } => ok(f) && any(fx, &|_| true),
                Fx::Remove { .. } => true,
                Fx::EachOpp { fx } => any(fx, ok),
                Fx::Choose { of, .. } => of.iter().any(|o| any(o, ok)),
                _ => false,
            })
        }
        self.idx(id).map(|i| &self.def(self.bf[i].real()).r).is_some_and(|r| r.equip.as_ref().is_some_and(|q| q.doom) || r.trig.iter().any(|t| t.on == Ev::EnterSelf && any(&t.fx, ok)))
    }
    /// Draws whenever another creature of its controller leaves (Dour Port-Mage): in a loop it can't be left out.
    fn draws_for_others(&self, c: CardId) -> bool {
        self.def(c).r.trig.iter().any(|t| t.on == Ev::LeftAlive && t.fx.iter().any(|x| matches!(x, Fx::Draw { .. })))
    }
    /// Within a loop without end that takes one permanent after the other, with a card drawn each time and too few of them: who draws, and
    /// what can return it to its owner's hand (Venser, Aether Channeler).
    fn goes_home(&self, p: u8, f: &Filter, src: u32) -> Option<(u32, u32)> {
        if self.depth > 0 { return None }
        let who = (0..self.bf.len()).find(|&i| self.bf[i].ctrl == p && !self.bf[i].blank && self.draws_for_others(self.bf[i].card) && self.targetable(i, p) && !self.is_commander(&self.bf[i]))?;
        (0..self.bf.len()).filter(|&i| i != who && self.bf[i].ctrl == p && self.targetable(i, p) && self.fits_at(f, i, p, src)).find_map(|i| {
            let m = &self.bf[i];
            let card = m.real();
            if self.def(card).token || m.copy || m.myriad || self.bars(self.def(card)) || self.draws(i) { return None }
            let back = |fxs: &'static [Fx]| fxs.iter().find_map(|x| match x { Fx::Remove { how: How::Bounce, to: Sel::Target(f) } => Some(f), _ => None });
            let to = self.def(card).r.trig.iter().filter(|t| t.on == Ev::EnterSelf).flat_map(|t| &t.fx).find_map(|x| match x {
                Fx::Choose { of, .. } => of.iter().find_map(|o| back(o)),
                x => back(std::slice::from_ref(x)),
            })?;
            let theirs = (0..self.bf.len()).filter(|&j| self.bf[j].ctrl != p && self.targetable(j, p) && self.fits_at(to, j, p, m.id) && !self.dear(j, p)).count();
            (theirs > 0 && self.pl[p as usize].library.len() < KEEP + theirs && self.fits_at(to, who, p, m.id)).then_some((self.bf[who].id, m.id))
        })
    }
    /// Does it draw, whether its controller likes or not, as it is flickered?
    fn draws(&self, i: usize) -> bool {
        let m = &self.bf[i];
        self.def(m.real()).r.trig.iter().any(|t| (t.on == Ev::EnterSelf || t.on == Ev::Leave && t.f.0.iter().any(|f| f.this))
            && t.fx.iter().any(|x| matches!(x, Fx::Draw { .. } | Fx::ManifestDread { .. } | Fx::HideBest { .. })))
    }
    /// Mana in the pool, what the untapped sources make, Treasures included.
    fn wealth(&self, p: u8) -> i32 { self.mana_available(p) }
    /// Taps what comes back untapped, pays for a copy, resolves it and what it triggers. How much mana there is then.
    fn loop_round(&mut self, p: u8, set: &[u32], copier: u32, under_you: bool) -> i32 {
        self.owing = 0;
        let free = self.float_for(p, set);
        let Some(i) = self.idx(copier) else { return -1 };
        let v = self.view(i);
        let Some((k, a)) = self.def(v.card).r.act.iter().enumerate().find(|(_, a)| matches!(a.fx.first(), Some(Fx::CopyTrigger))) else { return -1 };
        let cost = self.act_cost(p, a, v, 0);
        if free < cost.mv() {
            if !self.can_pay(p, &cost, Some(&v), copier) { return -1 }
            self.pay(p, &cost, Some(&v), copier);
        }
        let i = self.idx(copier).unwrap();
        self.wear_copier(p, i, k, a, v);
        say!(self, "    {} copies the trigger", self.def(v.card).name);
        self.flicker(set, p, under_you, false);
        self.settle();
        // what the sources that came back will make counts
        self.wealth(p)
    }
    /// Adds the mana of sources that are about to be untapped to the pool. Returns mana that only pays for the copy (The Mightstone and Weakstone).
    fn float_for(&mut self, p: u8, set: &[u32]) -> i32 {
        let mut only = 0;
        let mut later = vec![];
        for &id in set {
            let Some(i) = self.idx(id) else { continue };
            let m = &self.bf[i];
            if m.tapped || m.blank || m.detained.is_some() || m.types & CREATURE != 0 && m.sick && m.kw & HASTE == 0 { continue }
            let d = self.def(m.card);
            let Some(a) = d.r.mana.iter().find(|a| !a.sac && !a.feed && a.energy == 0) else { continue };
            if a.only.is_some() { only += a.n; self.bf[i].tapped = true; continue }
            if a.filter.is_some() { if a.n > 1 { later.push((id, a.n)) } continue }
            if a.taps_creature {
                let c = set.iter().filter_map(|&x| self.idx(x)).find(|&j| self.bf[j].types & CREATURE != 0 && !self.bf[j].tapped && self.def(self.bf[j].card).r.mana.is_empty());
                let Some(j) = c else { continue };
                self.bf[j].tapped = true;
            }
            self.bf[i].tapped = true;
            self.prick(p, i);
            let mask = self.makes(p, a);
            self.add_one(p, mask, a.n);
        }
        // lands that something untaps
        let more = self.untaps(p, set);
        let mut lands: Vec<(i32, usize)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & LAND != 0 && !self.bf[i].tapped && self.bf[i].detained.is_none())
            .filter_map(|i| self.def(self.bf[i].card).r.mana.iter().filter(|a| a.filter.is_none() && !a.sac && a.charge >= 0 && a.only.is_none() && a.cond.as_ref().map_or(true, |k| self.cond(k, &self.ctx(p, self.view(i))))).map(|a| a.n).max().map(|n| (-n, i))).collect();
        lands.sort();
        let tapped = self.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0 && m.tapped).count();
        for (n, i) in lands.into_iter().take(more.saturating_sub(tapped)) {
            self.bf[i].tapped = true;
            self.prick(p, i);
            let mask = self.def(self.bf[i].card).r.mana.iter().filter(|a| a.filter.is_none() && a.n == -n && a.life == 0).fold(0, |k, a| k | self.makes(p, a));
            self.add_one(p, mask, -n);
        }
        // Signets
        for (id, n) in later {
            if self.pl[p as usize].pool.iter().sum::<i32>() == 0 {
                // the Treasure of the round before, if this round makes another
                let again = set.iter().filter_map(|&x| self.idx(x)).any(|i| self.def(self.bf[i].card).r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(|x| matches!(x, Fx::Token { .. }))));
                let gem = self.bf.iter().position(|m| m.ctrl == p && !m.tapped && !m.blank && self.def(m.card).token && self.def(m.card).r.mana.iter().any(|a| a.sac && a.n == 1 && a.only.is_none()));
                let (true, Some(j)) = (again, gem) else { continue };
                self.leave(j, How::Sacrifice);
                self.pl[p as usize].pool[5] += 1;
            }
            let i = self.idx(id).unwrap();
            self.bf[i].tapped = true;
            let own = self.deck(p).colors;
            let q = &mut self.pl[p as usize];
            let k = (0..6).rev().max_by_key(|&k| (k == 5 && q.pool[5] > 0, q.pool[k])).unwrap();
            q.pool[k] -= 1;
            let mut n = n;
            for c in (0..5).cycle().filter(|c| own >> c & 1 == 1) { if n == 0 { break } q.pool[c] += 1; n -= 1 }
        }
        only
    }
    fn add_one(&mut self, p: u8, mask: u8, n: i32) {
        let q = &mut self.pl[p as usize];
        let k = (0..5).filter(|k| mask >> k & 1 == 1).min_by_key(|&k| q.pool[k]).unwrap_or(5);
        q.pool[k] += n;
    }
    /// How many lands these untap as they enter.
    fn untaps(&self, p: u8, set: &[u32]) -> usize {
        set.iter().filter_map(|&x| self.idx(x)).map(|i| {
            let card = self.bf[i].real();
            let n: i32 = self.def(card).r.trig.iter().filter(|t| t.on == Ev::EnterSelf).flat_map(|t| &t.fx).map(|x| if let Fx::UntapLands { n: Num::Lit(n) } = x { *n } else { 0 }).sum();
            if n == 0 { return 0 }
            (n * (1 + self.enter_rules(&self.view(i)).0[p as usize])) as usize
        }).sum()
    }
    /// The kinds of mana a loop leaves over (bits, 32: colourless), if each round makes more than the copy costs.
    fn spare_mana(&self, p: u8, _set: &[u32]) -> u8 {
        let mut g = self.shallow();
        g.log = None;
        let src: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && !m.tapped && m.types & LAND == 0 && self.targetable(self.idx(m.id).unwrap(), p) && !self.def(m.card).token).map(|m| m.id).collect();
        let had: i32 = g.pl[p as usize].pool.iter().sum();
        let free = g.float_for(p, &src);
        let made = g.pl[p as usize].pool.iter().sum::<i32>() - had;
        if made + free.min(2) < 3 { return 0 }
        let mut mask = 0;
        for id in src {
            let m = &self.bf[self.idx(id).unwrap()];
            for a in self.def(m.card).r.mana.iter().filter(|a| a.only.is_none() && !a.sac) { mask |= self.makes(p, a) }
        }
        if self.untaps(p, &self.bf.iter().filter(|m| m.ctrl == p).map(|m| m.id).collect::<Vec<_>>()) > 0 {
            for m in self.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0) { for a in &self.def(m.card).r.mana { mask |= self.makes(p, a) } }
        }
        if mask == 0 { 32 } else { mask }
    }
    /// Rounds that flicker nothing but the mana sources: as much as anyone wants.
    fn loop_mana(&mut self, p: u8, mask: u8) {
        for k in 0..6 { if mask >> k & 1 == 1 && self.pl[p as usize].pool[k] < 20 { self.pl[p as usize].pool[k] = 20 } }
    }
    /// Between two copies the player may cast instants, and spells with flash.
    fn loop_casts(&mut self, p: u8) {
        for _ in 0..12 {
            if self.over || !self.pl[p as usize].alive { return }
            let acts: Vec<Action> = self.actions(p, true).into_iter().filter(|a| matches!(a, Action::Cast(f, _) if self.from_card(p, *f).is_some_and(|c| !self.def(c).r.spell.iter().any(|x| matches!(x, Fx::Flicker { later: true, .. }))
                && !(self.draws_for_others(c) && self.pl[p as usize].library.len() < KEEP + self.opp_board(p))))).collect();
            let r = self.ranked(p, acts);
            let all_flash = |a: &Action| matches!(a, Action::Cast(f, _) if self.from_card(p, *f).is_some_and(|c| self.def(c).r.spell.iter().any(|x| matches!(x, Fx::FlashTurn))));
            // with mana to spare: first what lets everything else be cast
            let first = r.iter().find(|x| !self.pl[p as usize].flash && all_flash(&x.1)).or_else(|| r.first().filter(|x| x.0 > 0.05)).map(|x| x.1);
            let Some(a) = first else { return };
            self.act(p, a);
        }
    }
    /// A loop that only pays for itself: with the mana that takes no part in it, first what lets p cast anything now, then sources of mana.
    fn loop_grows(&mut self, p: u8) -> bool {
        // the loop's own sources stay untapped
        let kept: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && !m.tapped && m.types & LAND == 0 && !self.def(m.card).token && self.mana_of(self.def(m.card)) > 0).map(|m| m.id).collect();
        for &id in &kept { let i = self.idx(id).unwrap(); self.bf[i].tapped = true }
        let flash = self.pl[p as usize].flash;
        let a = self.actions(p, true).into_iter().filter_map(|a| {
            let f = match a {
                Action::Cast(f, _) => f,
                // Emergence Zone
                Action::Ability(id, k, _) => {
                    let m = &self.bf[self.idx(id)?];
                    return (!flash && self.acts(m).get(k as usize)?.fx.iter().any(|x| matches!(x, Fx::FlashTurn))).then_some((9, m.card, a));
                }
                _ => return None,
            };
            let c = self.from_card(p, f)?;
            let opens = self.opens(c);
            (if flash { self.feeds_loop(c) } else { opens }).then_some((self.def(c).mv, c, a))
        }).min_by_key(|x| (x.0, x.1));
        if let Some((_, _, a)) = a { self.act(p, a) }
        for id in kept { if let Some(i) = self.idx(id) { self.bf[i].tapped = false } }
        a.is_some()
    }
    /// Lets its caster cast everything as though it had flash.
    fn opens(&self, c: CardId) -> bool { self.def(c).r.spell.iter().any(|x| matches!(x, Fx::FlashTurn)) }
    /// Makes mana again each time it is flickered.
    fn feeds_loop(&self, c: CardId) -> bool {
        let d = self.def(c);
        d.types & PERMANENT != 0 && (self.mana_of(d) > 0 && d.types & CREATURE == 0 || d.r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(|x| matches!(x, Fx::UntapLands { .. }))))
    }
    /// The attack will start a loop without end: the lands pay for what lets p cast the rest within it (and for one more source of mana, if
    /// the loop only pays for itself). Everything else can wait: it is cast within the loop, or in the second main phase.
    pub(crate) fn keep_for_loop(&self, p: u8, acts: &mut Vec<Action>) {
        if self.phase != Phase::Main1 || self.depth > 0 || self.deck(p).combos.is_empty() || !self.flicker_attacker(p) || self.trigger_copier(p).is_none() { return }
        if !self.deck(p).combos.iter().map(|&k| &self.db.combos[k]).any(|c| c.triggered && c.need.iter().all(|n| self.piece(p, n).0 >= 1.0)) { return }
        let q = &self.pl[p as usize];
        let zone = self.bf.iter().any(|m| m.ctrl == p && !m.tapped && self.acts(m).iter().any(|a| a.fx.iter().any(|x| matches!(x, Fx::FlashTurn))));
        let draws = || (0..self.bf.len()).any(|i| self.bf[i].ctrl == p && self.draws(i));
        if !zone && !q.hand.iter().any(|&c| self.opens(c)) && !(q.library.iter().any(|&c| self.opens(c)) && draws()) { return }
        let lands: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & LAND != 0 && !self.bf[i].tapped).map(|i| self.mana_at(i)).sum();
        let rocks: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & LAND == 0 && self.feeds_loop(self.bf[i].card)).map(|i| if self.bf[i].types & CREATURE != 0 { 3 } else { self.mana_of(self.def(self.bf[i].card)) }).sum();
        let more = q.hand.iter().filter(|&&c| self.feeds_loop(c)).map(|&c| self.def(c).mv).min();
        let open = 2;
        let keep = if rocks > 2 { open } else { open + more.unwrap_or(1) };
        acts.retain(|&a| {
            let (cost, feeds) = match a {
                Action::Cast(f, x) => { let Some(c) = self.from_card(p, f) else { return true }; (self.spell_cost(p, c, f, x).mv(), self.feeds_loop(c)) }
                Action::Ability(id, k, _) => { let Some(i) = self.idx(id) else { return true }; if zone && self.acts(&self.bf[i]).get(k as usize).is_some_and(|a| a.fx.iter().any(|x| matches!(x, Fx::FlashTurn))) { return false } (0, false) }
                _ => (0, false),
            };
            cost == 0 || lands - cost >= if feeds { open } else { keep } || lands < open
        });
    }
    /// Cards a loop without end leaves in the library: fewer while it still looks for what lets p cast the rest at once.
    fn leaves(&self, p: u8) -> usize {
        let q = &self.pl[p as usize];
        if self.copying && !q.flash && q.library.iter().any(|&c| self.opens(c)) && self.bf.iter().any(|m| m.ctrl == p && !m.tapped && m.types & LAND != 0) { 5 } else { KEEP }
    }
    /// A creature that grows whenever another one is exiled is as big as its controller likes.
    fn loop_counters(&mut self, p: u8) {
        let grows: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::ExiledFromField)).map(|m| m.id).collect();
        for id in grows {
            let real = |m: &Perm| m.ctrl == p && m.id != id && m.types & CREATURE != 0 && !self.def(m.card).token && !m.copy;
            if !self.bf.iter().any(real) { continue }
            if let Some(i) = self.idx(id) { self.bf[i].counters = self.bf[i].counters.max(200) }
        }
    }
    /// An opponent removes what copies the trigger in response.
    fn answered(&mut self, p: u8, copier: u32) -> bool {
        self.breaks(p, &[copier], &|_, _| true)
    }
    /// Would this play take the mana, or the time, that copying the trigger of the attack needs? It can wait for the second main phase.
    pub(crate) fn better_copied(&self, p: u8, a: Action) -> bool {
        if self.phase != Phase::Main1 || self.depth > 0 || !self.flicker_attacker(p) || self.can_copy(p).is_none() { return false }
        let w = self.weights(p);
        let mut now = self.probe();
        now.act(p, a);
        if now.over || now.can_copy(p).is_some() && now.mana_available(p) >= self.mana_available(p) { return false }
        let mut first = self.probe();
        let v = [&mut now, &mut first].map(|g| {
            g.phase = Phase::Combat;
            g.combats(None);
            g.phase = Phase::Main2;
            if g.over || !g.pl[p as usize].alive { g.score(p, &w) } else { g.score(p, &w) + g.prospects(p) }
        });
        v[1] > v[0] + 0.05
    }

    // ---- other rules
    /// The creature whose copy does most as it enters, if one is worth it.
    pub(crate) fn pick_clone(&self, p: u8, card: CardId, f: &Filter) -> Option<CardId> {
        let mut kinds: Vec<(f32, CardId)> = vec![];
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            // (the filter says whose; a legend of somebody else's can be there twice)
            // --- named (one that keeps saying that the legend rule doesn't apply)
            let ours = self.def(m.card).legendary && !self.def(card).r.keeps_many && !self.def(card).r.own_name && self.bf.iter().any(|o| o.ctrl == p && o.card == m.card);
            if ours || m.turned || kinds.iter().any(|k| k.1 == m.card) || !self.fits_at(f, i, p, 0) { continue }
            kinds.push((self.creature_value(i), m.card));
        }
        kinds.sort_by(|a, b| b.0.total_cmp(&a.0));
        kinds.truncate(6);
        let k = if self.depth > 0 { 0 } else { self.try_each(p, kinds.len(), |g, k| {
            g.copy_choice = Some(kinds[k].1);
            g.enter(card, p, p, 0, false, false, None);
        }) };
        kinds.get(k).map(|x| x.1)
    }
    /// An opponent lets p cast spells only as sorceries.
    pub(crate) fn only_sorcery_timing(&self, p: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.sorcery_timing)
    }
    /// A double-faced land: is the back the better side now?
    pub(crate) fn better_side(&self, p: u8, front: CardId, back: CardId) -> bool {
        let mask = |c: CardId| self.def(c).r.mana.iter().fold(0, |k, a| k | self.makes(p, a));
        self.color_gain(p, mask(back)) > self.color_gain(p, mask(front))
    }
    pub(super) fn counter_abilities(&self, q: u8, v: &View) -> Vec<Action> {
        self.bf.iter().filter(|m| m.ctrl == q && !m.blank).filter_map(|m| {
            // --- staples
            if let Some(a) = self.engraved_answer(q, m, v) { return Some(a) }
            let k = self.def(m.card).r.act.iter().position(|a| matches!(a.fx.first(), Some(Fx::Counter { f, .. }) if self.fits(f, v, q, m.id)))?;
            Some(Action::Ability(m.id, k as u8, 0)).filter(|&a| self.legal(q, a))
        }).collect()
    }
    /// The first one that p's spell can't be paid off against.
    pub(super) fn counter_ability(&self, q: u8, p: u8, v: &View) -> Option<Action> {
        self.counter_abilities(q, v).into_iter().find(|&a| self.price(a).is_none_or(|n| !self.can_pay(p, &Cost { g: n, ..Cost::default() }, None, 0)))
    }
    /// q counters p's spell with an ability of a permanent (Glen Elendra Archmage).
    pub(super) fn counter_by_ability(&mut self, q: u8, p: u8, card: CardId, x: i32, v: &View) -> bool {
        let Some(a) = self.counter_ability(q, p, v) else { return false };
        let back = v.types & INSTANT != 0 && self.def(card).r.spell.iter().any(|f| matches!(f, Fx::Counter { .. }));
        if !(if back { self.wants_back(q) } else { self.wants_counter(q, p, card, x) }) { return false }
        say!(self, "  {} responds:", self.name(q));
        let (price, by) = (self.price(a), self.source_card(a));
        self.struck = false;
        self.act(q, a);
        // --- staples (a copy of a counterspell can be countered itself)
        if self.casts_engraved(a) && !self.struck { return false }
        // --- axonil
        if self.over || !self.pl[q as usize].alive { return false }
        !self.buys_off(p, price, by)
    }
}
