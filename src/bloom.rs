//! What the four Bloomburrow precons (Bello, Zinnia, Ms. Bumbleflower, Hazel) brought and other cards use as well: Classes, emblems, tempting offers, gifts, offspring for
//! other spells, tokens that come with tokens, escape, control for as long as something lasts. A child module of game.rs; what has to be looked for goes by `Any::bloom`
//! and the flags after it.
use super::*;
use crate::say;

/// X in `Action::Cast` for a creature spell cast with the offspring that a permanent lends (`Rules::lend_kid`): KID - x, x being X without it.
pub const KID: i32 = -1000;

/// Two costs in one.
pub(super) fn both(mut a: Cost, b: Cost) -> Cost {
    for i in 0..5 { a.c[i] += b.c[i] }
    a.g += b.g;
    a
}

impl Game {
    // ---- numbers and conditions
    pub(super) fn num_bloom(&self, n: &Num, c: &Ctx) -> i32 {
        let src = self.idx(c.src.id).map(|i| &self.bf[i]);
        match n {
            Num::Level => 1 + src.map_or(0, |m| m.level),
            Num::Ticks => src.map_or(0, |m| m.ticks),
            Num::Golds => self.pl[c.ctrl as usize].golds,
            Num::ThatHand => self.pl[c.that as usize].hand.len() as i32,
            Num::Attacked => self.pl.iter().map(|q| q.raiders).sum(),
            _ => unreachable!(),
        }
    }
    pub(super) fn cond_bloom(&self, k: &Cond, c: &Ctx) -> bool {
        let mark = || self.idx(c.src.id).and_then(|i| self.bf[i].mark);
        match k {
            Cond::Blessed => self.pl[c.ctrl as usize].blessed,
            Cond::Golden => self.gold_now,
            Cond::FirstGain => c.that == c.ctrl && self.pl[c.that as usize].gained == c.n,
            Cond::ThatIsMarked => mark() == Some(c.that),
            Cond::ItIsMarked => mark() == Some(c.it.ctrl),
            Cond::AfterBlocks => self.phase == Phase::Combat && !self.declaring && !self.before_blocks && self.active != c.ctrl && self.bf.iter().any(|m| m.attacking.is_some()),
            _ => unreachable!(),
        }
    }
    /// The colours among p's permanents.
    pub(super) fn hues_here(&self, p: u8) -> u8 { (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p).fold(0, |k, i| k | self.view(i).colors) & 31 }
    pub(super) fn gold_twice(&self, p: u8) -> bool { self.bf.iter().any(|m| m.ctrl == p && !m.blank && (1..=m.level + 1).contains(&self.def(m.card).r.gold_level)) }

    // ---- what the pilot thinks of it
    pub(crate) fn bloom_value(&self, p: u8) -> f32 {
        self.bf.iter().filter(|m| m.ctrl == p && m.level > 0 && !m.blank).map(|m| 2.6 * m.level as f32).sum::<f32>()
            + self.pl[p as usize].emblems.iter().map(|&k| self.def(k).r.value.unwrap_or(7.0)).sum::<f32>()
            + 0.6 * self.bf.iter().filter(|m| m.ctrl != p && m.types & CREATURE != 0 && m.vowed >> p & 1 == 1).map(|m| m.p.max(0) as f32 * 0.4).sum::<f32>()
            + 0.8 * self.bf.iter().filter(|m| m.prized >> p & 1 == 1).count() as f32
    }

    // ---- casting
    /// p may play cards from the top of the library now.
    pub(crate) fn from_the_top(&self, p: u8) -> bool {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).any(|m| self.def(m.card).r.from_top.as_ref().is_some_and(|k| self.cond(k, &self.ctx(p, self.view(self.idx(m.id).unwrap())))))
    }
    /// An emblem lets p cast this from hand for nothing (its X is 0 then, and it can't be cast for another alternative cost: such spells are paid for).
    pub(super) fn plays_free(&self, p: u8, card: CardId, x: i32) -> bool {
        let d = self.def(card);
        // (with an X only for X = 0; what is paid for further targets or kicks is paid all the same)
        (d.cost.x == 0 || x == 0 || d.r.multikicker.is_some()) && !(x == 1 && d.r.other.is_some()) && (self.pl[p as usize].emblems.iter().any(|&k| self.def(k).r.free_hand) || self.has(p, |r| r.free_hand))
    }
    /// The card that stands for the offspring that p's creature spells have, and its cost.
    pub(crate) fn kid_of(&self, p: u8) -> Option<(CardId, Cost)> {
        if !self.any.kids { return None }
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).find_map(|m| { let d = self.def(m.card); Some((*d.loans.first()?, d.r.lend_kid?)) })
    }
    pub(super) fn kid_legal(&self, p: u8, f: From, x: i32) -> bool {
        let (Some((_, k)), Some(card)) = (self.kid_of(p), self.from_card(p, f)) else { return false };
        self.def(card).types & CREATURE != 0 && x >= 0 && self.legal(p, Action::Cast(f, x)) && self.can_pay(p, &both(self.spell_cost(p, card, f, x), k), Some(&self.view_from(card, p, f)), 0)
    }
    /// The creature with this id has entered, and its offspring was paid for.
    pub(super) fn kid_comes(&mut self, loan: CardId, id: u32, p: u8) {
        let Some(v) = self.idx(id).map(|i| self.view(i)) else { return };
        for (k, t) in self.def(loan).r.trig.iter().enumerate().filter(|(_, t)| t.on == Ev::Kid) { let _ = t; self.queue.push(Pending { src: View { card: loan, ..v }, ctrl: p, idx: k as u8, it: v, that: p, n: 0, x: 0 }) }
    }
    /// Does the first `counter` of this counterspell of q's fit?
    pub(super) fn first_counter(&self, r: &Rules, q: u8, v: &View) -> bool {
        r.spell.iter().find_map(|x| match x { Fx::Counter { f, .. } => Some(f), _ => None }).is_some_and(|f| self.fits(f, v, q, 0))
    }
    pub(super) fn beast_safe(&self, p: u8, card: CardId) -> bool { self.pl[p as usize].sure_beasts && self.def(card).types & CREATURE != 0 }
    /// What p could sacrifice for such a cost, the least of it first.
    pub(crate) fn many(&self, p: u8, f: &Filter, id: u32) -> Vec<u32> { self.fodder(p, &FNum { f: f.clone(), n: Num::Lit(1) }, id) }
    pub(super) fn sac_many(&mut self, p: u8, f: &Filter, v: View, x: i32) {
        let all = self.many(p, f, v.id);
        let n = (x.max(0) as usize).min(all.len());
        let ids = self.choose_perms(p, "Sacrifice which #?", Some(v.card), |_| all.clone(), n, n, |_| all[..n].to_vec());
        if !ids.is_empty() { say!(self, "    sacrifices {n}") }
        self.go_together(&ids, How::Sacrifice, true);
    }

    // ---- permanents
    pub(super) fn choose_mark(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        let mut of = self.opps(p);
        // --- names4 (a Siege; an Aura needs a target)
        if is_battle(self.bf[i].types) {
            let q = self.choose_player(p, "Which opponent protects it?", Some(card), &of, |g| g.pick_protector(p));
            if let (Some(q), Some(i)) = (q, self.idx(id)) { say!(self, "    {} protects it", self.name(q)); self.bf[i].mark = Some(q) }
            return;
        }
        // --- late
        let how = self.def(card).r.cursed.as_str();
        if !how.is_empty() {
            let of: Vec<u8> = (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive && (q == p && how != "opp" || q != p && self.open_to(q, p))).collect();
            if of.is_empty() { return }
            let q = self.choose_player(p, "Enchant which player?", Some(card), &of, |g| if how == "self" { Some(p) } else { g.biggest_threat(p).filter(|q| of.contains(q)).or(of.iter().copied().find(|&q| q != p)) });
            if let (Some(q), Some(i)) = (q, self.idx(id)) { say!(self, "    chooses {}", self.name(q)); self.bf[i].mark = Some(q) }
            return;
        }
        if self.def(card).text.starts_with("Enchant ") { of.retain(|&q| self.open_to(q, p)) }
        let weak = |g: &Game| { let c = g.ctx(p, g.card_view(card, p)); let v = g.players(&Sel::WeakOpp, &c); v.iter().find(|q| of.contains(q)).or(of.first()).copied() };
        let q = self.choose_player(p, "Enchant which opponent?", Some(card), &of, weak);
        if let (Some(q), Some(i)) = (q, self.idx(id)) { say!(self, "    chooses {}", self.name(q)); self.bf[i].mark = Some(q) }
    }
    /// A token enters where others come with it, or several kinds instead of one (`k`: so many times as many).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn enter_with_more(&mut self, card: CardId, owner: u8, ctrl: u8, x: i32, tapped: bool, haste: bool, attacking: Option<u8>, k: i32, look: &events::Look) -> u32 {
        let (mut card, was) = (card, card);
        for i in 0..self.bf.len() {
            if self.bf[i].ctrl != ctrl || self.bf[i].blank { continue }
            for (a, b, n) in &self.def(self.bf[i].card).r.swaps { if self.bf[i].level + 1 >= *n && self.db.index[a] == card { card = self.db.index[b] } }
        }
        let has = |g: &Game, f: &dyn Fn(&Rules) -> bool| g.bf.iter().filter(|m| m.ctrl == ctrl && !m.blank && f(&g.def(m.card).r)).count() as u32;
        let trio = ["Clue", "Food", "Treasure"].map(|n| self.db.index[n]);
        let mut all = vec![card];
        let m = has(self, &|r| r.token_trio);
        if m > 0 && (trio.contains(&card) || self.def(card).token && ["Clue", "Food", "Treasure"].iter().any(|s| self.def(card).kind_of(s))) {
            let set: Vec<CardId> = std::iter::once(card).chain(trio.into_iter().filter(|&t| self.def(t).name != self.def(card).name)).take(3).collect();
            all = set.repeat(3usize.pow((m - 1).min(3)));
        }
        // (each of these permanents adds as many as there are by then)
        let with = self.bf.iter().filter(|m| m.ctrl == ctrl && !m.blank).find_map(|m| self.def(m.card).r.token_with.as_ref()).map(|n| self.db.index[n]);
        let more = (1 << has(self, &|r| r.token_with.is_some()).min(5)) - 1;
        let mut first = None;
        let plain = events::Look::default();
        for _ in 0..k {
            for &t in &all {
                if first.is_some() && self.bf.iter().filter(|m| m.ctrl == ctrl).count() >= 150 { break }
                let t = self.arrayed(t, ctrl, if t == was { look } else { &plain });
                let id = self.enter_as(t, owner, ctrl, x, tapped, haste, attacking, false);
                first.get_or_insert(id);
                for _ in 0..if with.is_some() { more } else { 0 } {
                    if self.bf.iter().filter(|m| m.ctrl == ctrl).count() >= 150 { break }
                    let t = self.arrayed(with.unwrap(), ctrl, &plain);
                    let id = self.enter_as(t, ctrl, ctrl, 0, tapped, haste, attacking, false);
                    if let (Some(until), Some(i)) = (look.copy, self.idx(id)) { self.bf[i].until = until }
                }
            }
        }
        first.unwrap()
    }
    /// An instant or a sorcery with ascend: as it resolves, before anything else it does.
    pub(super) fn ascends(&mut self, p: u8) {
        if !self.pl[p as usize].blessed && self.bf.iter().filter(|m| m.ctrl == p).count() >= 10 { self.pl[p as usize].blessed = true; say!(self, "    {} has the city's blessing", self.name(p)) }
    }
    /// The city's blessing, and control that lasts as long as something else does. True: something changed.
    pub(super) fn bloom_state(&mut self) -> bool {
        for p in 0..self.pl.len() as u8 {
            if !self.pl[p as usize].blessed && self.rare(ASCENDS).any(|m| m.ctrl == p) && self.bf.iter().filter(|m| m.ctrl == p).count() >= 10 {
                self.pl[p as usize].blessed = true;
                say!(self, "    {} has the city's blessing", self.name(p));
                return true;
            }
        }
        let over = |g: &Game, h: &(u32, u32, u8, bool)| g.idx(h.0).is_none_or(|i| if h.3 { g.bf[i].shields <= 0 } else { g.idx(h.1).is_none_or(|j| g.bf[j].ctrl != h.2) });
        let Some(k) = self.holds.iter().position(|h| over(self, h)) else { return false };
        let (id, _, who, _) = self.holds.remove(k);
        let Some(i) = self.idx(id) else { return true };
        let m = &mut self.bf[i];
        if let Some(k) = m.claims.iter().rposition(|c| *c == (who, false)) { m.claims.remove(k); }
        let q = m.claims.last().map_or(m.owner, |c| c.0);
        if q != m.ctrl {
            (m.ctrl, m.stolen, m.sick, m.attacking, m.blocking) = (q, q != m.owner, true, None, false);
            say!(self, "    {} controls {} again", self.name(q), self.def(self.bf[i].card).name);
        }
        true
    }
    pub(super) fn wounded(&mut self, id: u32, by: u8, n: i32) {
        if let Some(w) = self.wounds.iter_mut().find(|w| w.0 == id) { w.1[by as usize] += n } else { let mut a = [0; 4]; a[by as usize] = n; self.wounds.push((id, a)) }
    }
    /// These have dealt combat damage: whoever is to draw for it does.
    pub(super) fn prizes(&mut self, dealt: &[View]) {
        for v in dealt {
            let Some(k) = self.idx(v.id).map(|i| self.bf[i].prized).filter(|&k| k != 0) else { continue };
            for q in 0..self.pl.len() as u8 { if k >> q & 1 == 1 && self.pl[q as usize].alive { self.draw(q, 1) } }
        }
    }
    /// What lasts until p's next turn ends.
    pub(super) fn bloom_turn(&mut self, p: u8) { for m in &mut self.bf { m.prized &= !(1 << p) } self.wounds.clear() }

    /// n mana, each in the colour that p's hand needs most.
    fn mana_as_needed(&mut self, p: u8, n: i32) {
        for _ in 0..n {
            let mask = self.deck(p).colors;
            let need = |k: usize| self.pl[p as usize].hand.iter().copied().chain(self.at_home(p).map(|x| x.1)).map(|h| (self.def(h).cost.c[k] as i32 - self.pl[p as usize].pool[k]).max(0)).sum::<i32>() * 10 - self.pl[p as usize].pool[k];
            let k = (0..5).filter(|k| mask >> k & 1 == 1).max_by_key(|&k| need(k)).unwrap_or(5);
            self.pl[p as usize].pool[k] += 1;
        }
    }
    /// n copies of the permanent `id` for me.
    #[allow(clippy::too_many_arguments)]
    fn copies(&mut self, id: u32, me: u8, n: i32, pt: Option<[i32; 2]>, common: bool, haste: bool, attacking: Option<u8>, until: Option<How>) {
        let Some(i) = self.idx(id) else { return };
        let (card, also) = (self.bf[i].card, self.bf[i].also);
        let besides: Vec<blocks::Shape> = if self.any.arms || self.any.named { self.bf[i].shapes.iter().filter(|s| s.copied).cloned().collect() } else { vec![] };
        let size = pt.or(self.bf[i].imprint.filter(|_| self.def(card).token || self.bf[i].copy).map(|x| x.0));
        for _ in 0..n.min(60) {
            // --- staples
            if self.swarms(me, card) { break }
            say!(self, "    {} gets a copy of {}", self.name(me), self.def(card).name);
            (self.token_copy, self.token_pt) = (Some(until), size);
            // --- named (what that copy is besides is copied, too)
            if !besides.is_empty() { self.garb = Some(Box::new(events::Garb { shapes: besides.clone(), ..Default::default() })) }
            let new = self.next_id;
            self.enter(card, me, me, 0, attacking.is_some(), haste, attacking);
            for m in self.bf.iter_mut().filter(|m| m.id >= new && m.card == card) { (m.common, m.also) = (common, also) }
        }
    }

    // ---- effects
    pub(super) fn apply_bloom(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::LevelUp => if let Some(i) = self.idx(c.src.id) { self.bf[i].level += 1; say!(self, "    level {}", self.bf[i].level + 1) },
            Fx::Tick => if let Some(i) = self.idx(c.src.id) { self.bf[i].ticks += 1 },
            Fx::Anew => c.used.clear(),
            Fx::Emblem { name } => { say!(self, "    {} gets an emblem", self.name(me)); self.pl[me as usize].emblems.push(self.db.index[name]) }
            Fx::Offer { fx } => {
                self.run(fx, c);
                for q in self.opps(me) {
                    if self.over { return }
                    let (src, that) = (c.src, c.that);
                    let go = |g: &mut Game, k: usize| if k == 1 { for p in [q, me] { let mut x = Ctx { that, ..g.ctx(p, src) }; g.run(fx, &mut x) } };
                    let k = self.ask_each(q, "Accept the tempting offer?", about, 2, |_, k| no_yes(k), go);
                    say!(self, "    {} {}", self.name(q), if k == 1 { "accepts" } else { "declines" });
                    go(self, k);
                }
            }
            Fx::Hold { f, may, shield } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
                let best = |g: &Game| { let w = g.weights(me); of(g).into_iter().filter(|&i| g.worth_keeping(i, me)).max_by(|&a, &b| { let v = |i: usize| (1.0 + w[g.side(i) as usize]) * g.perm_value(i); v(a).total_cmp(&v(b)) }) };
                let given = self.force.take_if(|t| *t & PLAYER == 0).and_then(|t| self.idx(t));
                let Some(i) = given.or_else(|| self.choose_perm(me, "Gain control of which #?", about, *may, of, best)) else { self.pl[me as usize].no_target = true; return };
                if self.side(i) == me && !*shield { return }
                let Some(i) = self.aim_theft(i, me, false) else { self.pl[me as usize].no_target = true; return };
                if *shield { self.bf[i].shields += 1 }
                // (it is only controlled while the source is there and still its controller's)
                if !*shield && self.idx(c.src.id).is_none_or(|j| self.bf[j].ctrl != me) { return }
                self.holds.push((self.bf[i].id, c.src.id, me, *shield));
                self.take_control(i, me);
                c.it = self.view(i);
            }
            Fx::HideMore { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let best = |g: &Game| (0..seen.len()).max_by_key(|&k| if g.def(seen[k]).cost.x > 0 { 0 } else { g.def(seen[k]).mv });
                if let Some(k) = self.choose_seen(me, "Hide which of these cards?", about, false, &seen, |_, _| true, best) {
                    let card = seen.remove(k);
                    if let Some(i) = self.idx(c.src.id) { self.bf[i].kept.push((card, me)) } else { self.pl[me as usize].gone.push(card) }
                    self.hoarded(me);
                }
                self.to_bottom(me, seen);
            }
            Fx::PlayKept => {
                let src = c.src.id;
                let Some(kept) = self.idx(src).map(|i| self.bf[i].kept.clone()) else { return };
                let of: Vec<CardId> = kept.iter().map(|k| k.0).filter(|&k| if self.def(k).types & LAND != 0 { self.active == me && self.pl[me as usize].land_drops > 0 } else { self.castable_free(me, k) }).collect();
                if of.is_empty() { return }
                let go = |g: &mut Game, k: usize| {
                    let Some(&card) = of.get(k) else { return };
                    if let Some(i) = g.idx(src) { if let Some(j) = g.bf[i].kept.iter().position(|x| x.0 == card) { g.bf[i].kept.remove(j); } }
                    if g.def(card).types & LAND != 0 { g.pl[me as usize].land_drops -= 1; g.enter(card, me, me, 0, false, false, None); } else { g.resolve_spell(me, card, 0, false) }
                };
                let k = self.ask_each(me, "Play which card without paying for it?", about, of.len() + 1, |_, k| or_none(of.get(k).map(|&x| Pick::Card(x))), go);
                go(self, k);
            }
            Fx::FightGiver => {
                let giver = (0..self.bf.len()).find(|&j| !self.bf[j].blank && self.def(self.bf[j].card).loans.contains(&c.src.card));
                let (Some(i), Some(j)) = (self.idx(c.src.id), giver) else { return };
                let (a, b) = (self.view(i), self.view(j));
                if a.types & b.types & CREATURE == 0 { return }
                say!(self, "    {} fights {}", self.def(self.bf[i].card).name, self.def(b.card).name);
                self.dmg_perm(j, a.p, &a);
                if let Some(i) = self.idx(a.id) { self.dmg_perm(i, b.p, &b) }
            }
            Fx::WoundDraw => {
                let Some(w) = self.wounds.iter().find(|w| w.0 == c.src.id).map(|w| w.1) else { return };
                let all = self.by_turn((0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect());
                for q in all { if w[q as usize] > 0 { say!(self, "    {} draws {}", self.name(q), w[q as usize]); self.draw(q, w[q as usize]) } }
            }
            Fx::CopyOf { lore, of, n, pt, common, haste, attacking, until, twice, may } => {
                // --- named3 (an Esper Terra that isn't legendary copies itself without end)
                if *lore > 0 && self.saga_echo() { return }
                let n = self.num(n, c);
                let to = attacking.then_some(c.that);
                let go = |g: &mut Game, id: u32| {
                    let k = if twice.as_ref().zip(g.idx(id)).is_some_and(|(f, i)| g.fits_at(f, i, me, c.src.id)) { 2 } else { 1 };
                    let new = g.next_id;
                    g.copies(id, me, k * n, *pt, *common, *haste, to, *until);
                    // --- staples
                    if *lore > 0 { g.more_lore(new, *lore) }
                };
                let ids = match of {
                    Sel::Target(f) => {
                        let mut all: Vec<(f32, CardId, u32)> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, c.src.id) && self.targetable(i, me)).map(|i| (-self.perm_value(i), self.bf[i].card, self.bf[i].id)).collect();
                        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
                        if !self.is_human(me) { let mut seen = vec![]; all.retain(|x| !seen.contains(&x.1) && { seen.push(x.1); true }); all.truncate(6) }
                        if all.is_empty() { self.pl[me as usize].no_target = true; return }
                        let m = all.len() + *may as usize;
                        let k = self.ask_by(me, "Copy which #?", about, m, |_, k| or_none(all.get(k).map(|x| Pick::Perm(x.2))), |g| g.try_fight(me, m, |g, k| if let Some(x) = all.get(k) { go(g, x.2) }));
                        all.get(k).map(|x| x.2).into_iter().collect()
                    }
                    s => self.sel_perms(None, s, c),
                };
                for id in ids { go(self, id) }
            }
            Fx::Halves => {
                let v = c.it;
                // (not if it is still there, or was exiled instead)
                if self.idx(v.id).is_some() || self.slain == 0 { return }
                let half = |n: i32| (n + 1).div_euclid(2);
                for _ in 0..2 {
                    say!(self, "    {} gets half of {}", self.name(v.ctrl), self.def(v.card).name);
                    (self.token_copy, self.token_pt) = (Some(None), Some([half(v.p), half(v.t)]));
                    self.enter(v.card, v.ctrl, v.ctrl, 0, false, false, None);
                }
            }
            Fx::VowAll => {
                let mut gone = vec![];
                for q in self.by_turn((0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect()) {
                    let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                    let Some(i) = self.choose_perm(q, "Keep which creature?", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| g.stake(a).total_cmp(&g.stake(b)))) else { continue };
                    say!(self, "    {} keeps {}", self.name(q), self.def(self.bf[i].card).name);
                    self.bf[i].vowed |= 1 << me;
                    gone.extend(of(self).into_iter().filter(|&j| j != i && self.sacrificable(j)).map(|j| self.bf[j].id));
                }
                self.go_together(&gone, How::Sacrifice, true);
            }
            Fx::Namesakes => {
                let name = self.def(c.it.card).called();
                let ids: Vec<u32> = self.bf.iter().filter(|m| m.id != c.it.id && m.kw & INDESTRUCTIBLE == 0 && !m.turned && self.def(m.card).called() == name).map(|m| m.id).collect();
                if !ids.is_empty() { say!(self, "    and {} more", ids.len()) }
                self.leave_together(&ids, How::Destroy);
            }
            Fx::Refeed { n, fx } => for _ in 0..30 {
                if self.over || (self.pl[me as usize].gy.len() as i32) < *n { return }
                let (src, that) = (c.src, c.that);
                let go = |g: &mut Game, k: usize| if k == 1 {
                    g.exile_from_gy(me, &FNum { f: Filter::default(), n: Num::Lit(*n) }, *n as usize, src.card);
                    let mut x = Ctx { that, ..g.ctx(me, src) };
                    g.run(fx, &mut x);
                };
                let title = self.titled(me, || format!("Exile {n} cards from your graveyard and repeat this?"));
                let k = self.ask_each(me, &title, about, 2, |_, k| no_yes(k), go);
                if k == 0 { return }
                go(self, k);
            },
            Fx::PayBolt => {
                let mut n = 0u8;
                while n < 60 && self.can_pay(me, &Cost { g: n + 1, ..Cost::default() }, None, 0) { n += 1 }
                if n == 0 { return }
                let person = self.is_human(me);
                // nothing, everything, or what kills something
                let mut of: Vec<i32> = if person { (0..=n as i32).collect() } else {
                    [0, n as i32].into_iter().chain((0..self.bf.len()).filter(|&i| self.unwanted(i, me) && self.bf[i].types & CREATURE != 0).map(|i| self.bf[i].t - self.bf[i].dmg).filter(|k| (1..n as i32).contains(k))).collect()
                };
                of.sort();
                of.dedup();
                let src = c.src;
                let k = self.choose_number(me, "Pay how much for that much damage?", about, &of, |g| g.try_each(me, of.len(), |g, k| {
                    if of[k] == 0 { return }
                    g.pay(me, &Cost { g: of[k] as u8, ..Cost::default() }, None, 0);
                    let x = g.ctx(me, src);
                    match g.pick_damage_target(&Sel::AnyTarget, of[k], false, &x) { Some(crate::pilot::Target::Player(q)) => g.dmg_player(q, of[k], &src, false), Some(crate::pilot::Target::Perm(i)) => g.dmg_perm(i, of[k], &src), None => {} }
                }));
                let k = if person { of.get(k).copied().unwrap_or(0) } else { of[k] };
                if k == 0 { return }
                self.pay(me, &Cost { g: k as u8, ..Cost::default() }, None, 0);
                say!(self, "    pays {k}");
                match self.aim_damage(&Sel::AnyTarget, k, false, c) {
                    Some(crate::pilot::Target::Player(q)) => { say!(self, "    {k} damage to {}", self.name(q)); self.dmg_player(q, k, &src, false) }
                    Some(crate::pilot::Target::Perm(i)) => { say!(self, "    {k} damage to {}", self.def(self.bf[i].card).name); if let Some(i) = self.targeted(i, me) { self.dmg_perm(i, k, &src) } }
                    None => {}
                }
            }
            Fx::Prize => if let Some(i) = self.idx(c.it.id) { self.bf[i].prized |= 1 << me },
            Fx::Gambit => {
                say!(self, "    the attackers leave combat; another combat follows");
                for m in self.bf.iter_mut().filter(|m| m.attacking.is_some()) {
                    (m.attacking, m.at, m.blocked, m.tapped) = (None, 0, false, false);
                    m.shy |= 1 << me;
                    m.lend(MUST_ATTACK, true);
                }
                for m in &mut self.bf { m.blocking = false }
                self.fights.clear();
                self.unblocked.clear();
                self.extra_combat += 1;
            }
            Fx::Parley => {
                let all = self.by_turn((0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect());
                let mut n = 0;
                for &q in &all {
                    let Some(card) = self.pop_top(q) else { continue };
                    say!(self, "    {} reveals {}", self.name(q), self.def(card).name);
                    n += (self.def(card).types & LAND == 0) as i32;
                    self.pl[q as usize].library.push(card);
                    self.pl[q as usize].known_top = true;
                }
                self.pl[me as usize].pool[4] += n;
                self.gain(me, n);
                for q in all { self.draw(q, 1) }
            }
            Fx::Loyal { n, f } => { let n = self.num(n, c); for id in self.each(f, c) { if let Some(i) = self.idx(id) { if self.bf[i].types & PLANESWALKER != 0 { self.bf[i].charge += self.swelled(i, n, false) } } } }
            Fx::KeepCard => {
                let Some(i) = self.idx(c.src.id) else { return };
                let mut all: Vec<(u8, CardId)> = (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).flat_map(|q| self.pl[q as usize].gy.iter().map(move |&k| (q, k))).collect();
                all.sort();
                all.dedup();
                let lent = self.def(self.bf[i].card).r.lend_kept.is_some();
                // (abilities that a Food could use, else what an opponent could still use)
                let v = |g: &Game, (q, k): (u8, CardId)| {
                    let d = g.def(k);
                    let acts = d.r.act.iter().filter(|a| lent && d.types & CREATURE != 0 && a.zone == Zone::Battlefield && !a.fights()).count() as f32;
                    2.0 * acts.min(2.0) + if q == me { -0.8 - 0.1 * d.mv as f32 - d.gy as u8 as f32 } else { 0.1 * d.mv as f32 + d.gy as u8 as f32 }
                };
                let k = self.ask_by(me, "Exile which card from a graveyard?", about, all.len() + 1, |_, k| or_none(all.get(k).map(|x| Pick::Card(x.1))), |g| (0..all.len()).filter(|&k| v(g, all[k]) > 0.0).max_by(|&a, &b| v(g, all[a]).total_cmp(&v(g, all[b]))).unwrap_or(all.len()));
                let Some(&(q, card)) = all.get(k) else { return };
                let gy = &mut self.pl[q as usize].gy;
                gy.remove(gy.iter().position(|&x| x == card).unwrap());
                say!(self, "    exiles {} from {}'s graveyard", self.def(card).name, self.name(q));
                self.bf[i].kept.push((card, q));
                self.hoarded(q);
            }
            Fx::TokenMana { f } => {
                let ids = self.tappers(me, &FNum { f: f.clone(), n: Num::Lit(1) }, c.src.id);
                let idle = ids.iter().filter(|&&x| self.idx(x).is_some_and(|i| { let m = &self.bf[i]; (self.phase == Phase::Main2 || m.types & CREATURE == 0 || m.sick && m.kw & HASTE == 0) && self.def(m.card).r.mana.is_empty() })).count();
                let of: Vec<i32> = (0..=ids.len() as i32).collect();
                let n = self.choose_number(me, "Tap how many tokens for mana?", about, &of, |_| idle);
                for &x in &ids[..n.min(ids.len())] { if let Some(i) = self.idx(x) { self.bf[i].tapped = true } }
                say!(self, "    taps {n} tokens for mana");
                self.mana_as_needed(me, n as i32);
            }
            Fx::ExileSelfGy => if let Some(k) = self.pl[c.src.ctrl as usize].gy.iter().rposition(|&x| x == c.src.real) {
                let card = self.pl[c.src.ctrl as usize].gy.remove(k);
                self.pl[c.src.ctrl as usize].gone.push(card);
                self.hoarded(c.src.ctrl);
            },
            Fx::TopIs { f, fx, other } => {
                let Some(card) = self.pop_top(me) else { return };
                self.pl[me as usize].library.push(card);
                self.pl[me as usize].known_top = true;
                if self.fits(f, &self.card_view(card, me), me, 0) { say!(self, "    reveals {}", self.def(card).name); self.run(fx, c) } else { self.run(other, c) }
            }
            Fx::SureBeasts => self.pl[me as usize].sure_beasts = true,
            Fx::Give { fx } => {
                let of = self.opps(me);
                let weak = |g: &Game| { let x = g.ctx(me, c.src); g.players(&Sel::WeakOpp, &x).first().copied() };
                let Some(q) = self.choose_player(me, "The gift is for which opponent?", about, &of, weak) else { return };
                say!(self, "    a gift for {}", self.name(q));
                let mut x = Ctx { that: q, ..self.ctx(me, c.src) };
                self.run(fx, &mut x);
                let v = self.plain_view(self.deck(me).commander, me);
                self.emit(Ev::Gift, v, me);
            }
            _ => unreachable!(),
        }
    }
}
