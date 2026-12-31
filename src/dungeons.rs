//! Dungeons and the initiative (309, 720), and the last effects of the fourth round of cards by name. The dungeons themselves are entries of data/cards/common.json (`Rules::rooms`):
//! a room leads to others by their place in the list, one that leads nowhere completes the dungeon. What is remembered is in `Four` (src/names4.rs); tests in src/tests/names4.rs.
//! A child module of game.rs.
use super::*;
use crate::human::{yes_no, Pick};
use crate::say;

/// What a step through a dungeon is worth besides what its room does: it brings the last one nearer.
const STEP: f32 = 0.7;
const HELD: f32 = 4.0;

/// Effects written as data, for those that others are made of.
fn of(text: &str) -> Vec<Fx> { serde_json::from_str(text).unwrap() }

impl Game {
    // ---- dungeons
    /// p ventures: the next room of the dungeon p is in, or the first one of another.
    pub(super) fn venture(&mut self, p: u8, undercity: bool) {
        if self.over || !self.pl[p as usize].alive { return }
        // (still in the last room, whose ability set this off: that dungeon is completed, and another one begins)
        if let Some(&(_, d, r, _)) = self.named.four.dungeon.iter().find(|x| x.0 == p) { if self.def(d).r.rooms[r].to.is_empty() { self.completes(p, d) } }
        let (d, rooms) = match self.named.four.dungeon.iter().find(|x| x.0 == p) {
            Some(&(_, d, r, _)) => (d, self.def(d).r.rooms[r].to.clone()),
            None => {
                let all: &[&str] = if undercity { &["Undercity"] } else { &["Lost Mine of Phandelver", "Dungeon of the Mad Mage", "Tomb of Annihilation"] };
                // (the pilot goes through the shortest one that costs nothing)
                let k = self.ask_by(p, "Enter which dungeon?", None, all.len(), |_, k| Pick::Text(all[k].into()), |_| 0);
                (self.db.index[all[k]], vec![0])
            }
        };
        let words = |g: &Game, k: usize| { let r = &g.def(d).r.rooms[rooms[k]]; Pick::Text(format!("{}: {}", r.name, g.words(&r.fx))) };
        let k = self.ask_each(p, "Which room next?", None, rooms.len(), words, |g, k| g.enter_room(p, d, rooms[k]));
        self.enter_room(p, d, rooms[k]);
    }
    fn enter_room(&mut self, p: u8, d: CardId, k: usize) {
        let r = &self.def(d).r.rooms[k];
        say!(self, "    {} enters {} ({})", self.name(p), r.name, self.def(d).name);
        let mine = &mut self.named.four.dungeon;
        match mine.iter_mut().find(|x| x.0 == p) { Some(x) => (x.2, x.3) = (k, x.3 + 1), None => mine.push((p, d, k, 1)) }
        let mut c = self.ctx(p, self.plain_view(d, p));
        self.run(&r.fx, &mut c);
        self.settle();
        if !r.to.is_empty() || self.over || !self.named.four.dungeon.iter().any(|x| (x.0, x.1, x.2) == (p, d, k)) { return }
        self.completes(p, d);
        self.settle();
    }
    fn completes(&mut self, p: u8, d: CardId) {
        self.named.four.dungeon.retain(|x| x.0 != p);
        self.named.four.completed.push((p, d));
        say!(self, "    {} has completed {}", self.name(p), self.def(d).name);
        let v = self.plain_view(self.deck(p).commander, p);
        self.emit(Ev::Completed, v, p);
    }
    pub(super) fn take_initiative(&mut self, p: u8) {
        if !self.pl[p as usize].alive { return }
        say!(self, "    {} takes the initiative", self.name(p));
        self.named.four.initiative = Some(p);
        self.venture(p, true);
    }
    /// The upkeep of whoever has the initiative.
    pub(super) fn initiative_upkeep(&mut self, p: u8) { if self.named.four.initiative == Some(p) { self.venture(p, true) } }
    /// p is out: the active player has the initiative, or the next one in turn.
    pub(super) fn initiative_moves(&mut self, p: u8) {
        self.named.four.dungeon.retain(|x| x.0 != p);
        if self.named.four.initiative != Some(p) { return }
        let q = if self.active != p { Some(self.active) } else { self.opps(p).first().copied() };
        self.named.four.initiative = q;
        self.named.four.taken = q;
    }
    /// Combat damage of this source to q: does it bring the initiative along? (`settle` lets its new holder venture.)
    pub(super) fn initiative_hit(&mut self, src: &View, q: u8) {
        if self.named.four.initiative == Some(q) && src.types & CREATURE != 0 { (self.named.four.initiative, self.named.four.taken) = (Some(src.ctrl), Some(src.ctrl)) }
    }
    /// False: nobody has just taken it by damage.
    pub(super) fn initiative_taken(&mut self) -> bool {
        let Some(p) = self.named.four.taken.take() else { return false };
        self.take_initiative(p);
        true
    }
    /// What the page says about it.
    pub(crate) fn quest_of(&self, p: u8) -> String {
        let f = &self.named.four;
        let room = f.dungeon.iter().find(|x| x.0 == p).map(|x| self.def(x.1).r.rooms[x.2].name.clone());
        match (f.initiative == Some(p), room) { (true, Some(r)) => format!("initiative, {r}"), (true, None) => "initiative".into(), (false, r) => r.unwrap_or_default() }
    }
    pub(crate) fn dungeon_value(&self, p: u8) -> f32 {
        let f = &self.named.four;
        (if f.initiative == Some(p) { HELD } else { 0.0 }) + STEP * f.dungeon.iter().filter(|x| x.0 == p).map(|x| x.3 as f32).sum::<f32>() + 5.0 * STEP * f.completed.iter().filter(|x| x.0 == p).count() as f32
    }

    // ---- ninjutsu
    /// What putting this card from p's hand onto the battlefield by ninjutsu costs: its own, or what Satoru Umezawa gives.
    pub(crate) fn ninja_cost(&self, p: u8, f: From, card: CardId) -> Option<Cost> {
        let d = self.def(card);
        let less = |k: Cost| self.less_ninja(p, k);
        let own = d.r.sneak.filter(|_| d.r.ninjutsu).map(less);
        let lent = if self.any.named && matches!(f, From::Hand(_)) && d.types & CREATURE != 0 { self.bf.iter().filter(|m| m.ctrl == p && !m.blank).find_map(|m| self.def(m.card).r.ninjas).map(less) } else { None };
        match (own, lent) { (Some(a), Some(b)) => Some(if !self.can_pay(p, &a, None, 0) || b.mv() < a.mv() && self.can_pay(p, &b, None, 0) { b } else { a }), (a, b) => a.or(b) }
    }

    // ---- costs
    pub(super) fn use_ok4(&self, p: u8, a: &Act, v: &View) -> bool {
        (a.unlike == 0 || self.unlike_tokens(p, v.id).len() as i32 >= a.unlike)
            && a.behold.as_ref().is_none_or(|f| !self.beholdable(p, f, v.id).is_empty() || self.pl[p as usize].hand.iter().filter(|&&k| self.fits(f, &self.card_view(k, p), p, 0)).count() > (v.id == 0 && self.pl[p as usize].hand.contains(&v.card) && self.fits(f, v, p, u32::MAX)) as usize)
            && !(matches!(a.fx.first(), Some(Fx::Amulet)) && self.amulet_hues(p, v.id).is_empty())
    }
    /// Artifact tokens of p's, one for each name, the least valuable first.
    fn unlike_tokens(&self, p: u8, not: u32) -> Vec<u32> {
        let mut v: Vec<(f32, CardId, u32)> = (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl == p && m.id != not && m.types & ARTIFACT != 0 && self.view(i).token && self.sacrificable(i) })
            .map(|i| (self.perm_value(i), self.bf[i].card, self.bf[i].id)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
        let mut seen: Vec<CardId> = vec![];
        v.into_iter().filter(|x| { let new = !seen.iter().any(|&k| self.def(k).name == self.def(x.1).name); if new { seen.push(x.1) } new }).map(|x| x.2).collect()
    }
    fn beholdable(&self, p: u8, f: &Filter, not: u32) -> Vec<usize> { (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].id != not && self.fits_at(f, i, p, 0)).collect() }
    pub(super) fn pay4(&mut self, p: u8, a: &Act, v: &View) {
        if a.unlike > 0 {
            let n = a.unlike as usize;
            let mut ids: Vec<u32> = vec![];
            for _ in 0..n {
                let left = |g: &Game| -> Vec<usize> {
                    let had: Vec<&String> = ids.iter().filter_map(|&k| g.idx(k)).map(|i| &g.def(g.bf[i].card).name).collect();
                    (0..g.bf.len()).filter(|&i| { let m = &g.bf[i]; m.ctrl == p && m.id != v.id && m.types & ARTIFACT != 0 && g.view(i).token && g.sacrificable(i) && !had.contains(&&g.def(m.card).name) }).collect()
                };
                let hint = |g: &Game| left(g).into_iter().min_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)));
                let Some(i) = self.choose_perm(p, "Sacrifice which token? (Three with different names)", Some(v.card), false, left, hint) else { break };
                ids.push(self.bf[i].id);
            }
            for &id in &ids { if let Some(i) = self.idx(id) { say!(self, "    sacrifices {}", self.def(self.bf[i].card).name) } }
            self.leave_together(&ids, How::Sacrifice);
        }
        if let Some(f) = &a.behold {
            let here: Vec<u32> = self.beholdable(p, f, v.id).into_iter().map(|i| self.bf[i].id).collect();
            let hand: Vec<CardId> = self.pl[p as usize].hand.iter().copied().filter(|&k| self.fits(f, &self.card_view(k, p), p, 0)).collect();
            let show = |_: &Game, k: usize| if k < here.len() { Pick::Perm(here[k]) } else { Pick::Hand(hand[k - here.len()]) };
            let k = self.ask_by(p, "Exile which? (It comes back to hand when this leaves.)", Some(v.card), here.len() + hand.len(), show, |g| {
                let w = |k: usize| if k < here.len() { let i = g.idx(here[k]).unwrap(); g.perm_value(i) + if g.view(i).token { 0.0 } else { -0.5 } } else { g.want(p, hand[k - here.len()]) };
                (0..here.len() + hand.len()).min_by(|&a, &b| w(a).total_cmp(&w(b))).unwrap_or(0)
            });
            if let Some(&id) = here.get(k) {
                let i = self.idx(id).unwrap();
                let w = self.view(i);
                say!(self, "    beholds and exiles {}", self.def(w.card).name);
                self.leave(i, How::Exile);
                // (a token is gone, a commander that went home isn't exiled)
                if w.real != NO_CARD { if let Some(k) = self.pl[w.owner as usize].gone.iter().rposition(|&x| x == w.real) { self.pl[w.owner as usize].gone.remove(k); self.named.four.beheld = Some((w.real, w.owner)) } }
            } else if let Some(&card) = hand.get(k - here.len()) {
                let k = self.pl[p as usize].hand.iter().position(|&x| x == card).unwrap();
                self.pl[p as usize].hand.remove(k);
                say!(self, "    beholds and exiles {} from hand", self.def(card).name);
                self.named.four.beheld = Some((card, p));
            }
        }
    }
    /// The permanent whose cost beheld something enters: the card is exiled with it.
    pub(super) fn beholds(&mut self, id: u32, cast: bool) {
        let Some(x) = self.named.four.beheld.take() else { return };
        if let (true, Some(i)) = (cast, self.idx(id)) { self.bf[i].kept.push(x) } else { self.pl[x.1 as usize].gone.push(x.0) }
    }
    /// Waterbend: what of this cost is left once as few artifacts and creatures as needed are tapped for it.
    pub(super) fn bend_cost(&self, p: u8, k: Cost) -> Cost { Cost { g: (k.g as i32 - self.bent(p, &k).unwrap_or(0)) as u8, ..k } }
    pub(super) fn bend_act(&mut self, p: u8, a: &Act, v: View, x: i32, paid: &Cost) {
        let n = self.act_cost(p, &Act { bends: false, ..a.clone() }, v, x).g as i32 - paid.g as i32;
        for id in self.benders(p).into_iter().take(n.max(0) as usize) { let i = self.idx(id).unwrap(); self.bf[i].tapped = true; say!(self, "    taps {}", self.def(self.bf[i].card).name) }
        if self.any.leaders { self.bent_by(p, staples::WATER_BENT) }
    }
    /// The kinds of mana (bits as in `Source`) of which p could pay one without this permanent.
    fn amulet_hues(&self, p: u8, not: u32) -> Vec<u8> { (0..6u8).filter(|&k| self.can_pay(p, &Game::one_of(k), None, not)).collect() }
    fn one_of(k: u8) -> Cost { let mut c = Cost::default(); if k < 5 { c.c[k as usize] = 1 } else { c.h = (32, 1) } c }

    /// Somebody holds a card that copies any spell, a permanent spell, too (See Double).
    pub(super) fn seers(&self) -> bool {
        self.pl.iter().any(|q| q.hand.iter().any(|&k| self.def(k).copier && self.def(k).r.spell.iter().any(|f| matches!(f, Fx::CopySpell { f: Some(f), .. } if f.0.iter().any(|x| x.not_types & (INSTANT | SORCERY) != 0)))))
        // --- named5 (an ability that copies other spells than instants and sorceries: Drafna)
            || self.bf.iter().any(|m| !m.blank && self.def(m.card).r.act.iter().any(|a| a.fx.iter().any(|f| matches!(f, Fx::CopySpell { f: Some(f), .. } if f.0.iter().any(|x| x.types & PERMANENT != 0)))))
    }

    // ---- triggers and tokens
    /// A triggered ability of p's would make p sacrifice or exile a creature token of theirs, and may not (The Master, Multiplied).
    pub(super) fn keeps_token(&self, i: usize, how: How) -> bool {
        let m = &self.bf[i];
        matches!(how, How::Sacrifice | How::Exile) && self.named.four.trig_of == Some(m.ctrl) && m.types & CREATURE != 0 && self.view(i).token && self.has(m.ctrl, |r| r.keeps_tokens)
    }
    /// A creature has just entered under q's control and one of its own abilities has triggered for it: whoever has an Aboleth Spawn among the others may copy that.
    pub(super) fn spawn_window(&mut self, q: &Pending, fxs: &'static [Fx]) {
        if self.depth > 0 || q.src.id == 0 || q.src.id != q.it.id || q.src.types & CREATURE == 0 || fxs.is_empty() { return }
        let of: Vec<(u8, CardId)> = self.bf.iter().filter(|m| m.ctrl != q.ctrl && !m.blank && self.def(m.card).r.echoes_foes).map(|m| (m.ctrl, m.card)).collect();
        for (p, card) in of {
            if self.over || !self.pl[p as usize].alive { continue }
            let ctx = || Ctx { ctrl: p, src: q.src, it: q.it, that: if q.that == q.ctrl { p } else { q.that }, x: q.x, n: q.n, used: vec![], counting: false };
            let better = |g: &Game| {
                let w = g.weights(p);
                let mut h = g.probe();
                h.queue.clear();
                let mut c = ctx();
                h.run(fxs, &mut c);
                h.settle();
                h.score(p, &w) > g.score(p, &w) + 0.1
            };
            let title = self.titled(p, || format!("Copy the ability of {} ({})?", self.def(q.src.card).name, self.words(fxs)));
            if !self.choose_may(p, &title, Some(card), better) { continue }
            say!(self, "    {} copies the ability of {}", self.def(card).name, self.def(q.src.card).name);
            let rest = std::mem::take(&mut self.queue);
            let mut c = ctx();
            self.run(fxs, &mut c);
            self.settle();
            self.queue = rest;
        }
    }
    /// The loyalty abilities of all other planeswalkers, for one that has them, too.
    pub(super) fn sage_acts(&self, i: usize) -> Vec<(CardId, &'static Act)> {
        let mut seen = vec![self.bf[i].card];
        for m in self.bf.iter().filter(|m| m.types & PLANESWALKER != 0 && !m.blank) { if !seen.contains(&m.card) { seen.push(m.card) } }
        seen[1..].iter().filter(|&&k| !self.def(k).r.sages).flat_map(|&k| self.def(k).r.act.iter().filter(|a| a.loyalty.is_some()).map(move |a| (k, a))).collect()
    }
    /// The end of combat: what then becomes its other face again.
    pub(super) fn after_combat4(&mut self) {
        static BACK: std::sync::LazyLock<Vec<Fx>> = std::sync::LazyLock::new(|| of(r#"[{"do":"turn_back"}]"#));
        for id in std::mem::take(&mut self.named.four.turning) { if let Some(i) = self.idx(id) { let mut c = self.ctx(self.bf[i].ctrl, self.view(i)); self.run(&BACK, &mut c) } }
    }
    /// For the pilot: doubling what its other sources make lets it cast something that it couldn't.
    pub(crate) fn cube_helps(&self, p: u8, id: u32) -> bool {
        if self.active != p || self.phase == Phase::Combat { return false }
        let have = self.mana_available(p);
        let (now, then) = (have, 2 * (have - 3));
        if then <= now { return false }
        let q = &self.pl[p as usize];
        let _ = id;
        q.hand.iter().copied().chain(self.at_home(p).map(|x| x.1)).any(|k| { let d = self.def(k); d.types & LAND == 0 && !d.hold && (d.mv > now && d.mv <= then || d.cost.x > 0 && now >= 6) })
    }

    pub(super) fn apply_dungeons(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let m = me as usize;
        let about = Some(c.src.card);
        match fx {
            Fx::Initiative => self.take_initiative(me),
            Fx::Venture { undercity } => self.venture(me, *undercity),
            Fx::Runestone => {
                for _ in 0..2 {
                    let Some(card) = self.pop_top(me) else { break };
                    say!(self, "    exiles {} (playable)", self.def(card).name);
                    self.pl[m].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: me, any: false, by: 0 });
                }
                self.hoarded(me);
            }
            Fx::Lair => {
                let had = self.pl[m].hand.len();
                self.draw(me, 3);
                if self.over || self.pl[m].hand.len() <= had { return }
                let new = self.pl[m].hand.split_off(had);
                say!(self, "    reveals {}", self.list_names(&new));
                let mut cards: Vec<(CardId, u8)> = new.iter().filter(|&&k| self.def(k).types & LAND == 0).map(|&k| (k, me)).collect();
                let rest: Vec<CardId> = new.iter().copied().filter(|&k| self.def(k).types & LAND != 0).collect();
                self.pl[m].hand.extend(rest);
                self.cast_one(me, &mut cards, 99, After::Graveyard);
                self.pl[m].hand.extend(cards.into_iter().map(|x| x.0));
            }
            Fx::Throne => {
                static STRONG: std::sync::LazyLock<Vec<Fx>> = std::sync::LazyLock::new(|| of(r#"[{"do":"counters","n":3,"to":"it"},{"do":"lasts","kw":"hexproof","to":"it","until":"next"}]"#));
                let mut seen: Vec<CardId> = (0..10).map_while(|_| self.pop_top(me)).collect();
                say!(self, "    reveals {}", self.list_names(&seen));
                let of: Vec<CardId> = seen.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0).collect();
                let worth = |g: &Game, k: CardId| { let d = g.def(k); d.engine + d.p as f32 + 0.4 * d.t as f32 + if d.legendary && g.bf.iter().any(|x| x.ctrl == me && x.card == k) { -20.0 } else { 0.0 } };
                let k = self.choose_card(me, "Put which creature onto the battlefield?", about, false, &of, |g| (0..of.len()).max_by(|&a, &b| worth(g, of[a]).total_cmp(&worth(g, of[b]))));
                let card = k.map(|k| of[k]);
                if let Some(card) = card { seen.remove(seen.iter().position(|&x| x == card).unwrap()); }
                self.pl[m].library.extend(seen);
                if let Some(card) = card {
                    say!(self, "    {} enters", self.def(card).name);
                    self.place = Some(Place::Library);
                    let id = self.enter(card, me, me, 0, false, false, None);
                    if let Some(i) = self.idx(id) { c.it = self.view(i); self.run(&STRONG, c) }
                }
                self.shuffle_library(me);
            }
            Fx::Starforge => {
                let src = c.src.id;
                let arts = |g: &Game, not: u32| g.bf.iter().filter(|x| x.ctrl == me && !x.tapped && x.types & ARTIFACT != 0 && x.id != src && x.id != not).map(|x| x.id).collect::<Vec<_>>();
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let best = |g: &Game| all(g).into_iter().filter(|&i| g.bf[i].ctrl == me && g.can_attack(&g.bf[i])).max_by(|&a, &b| {
                    let v = |i: usize| { let m = &g.bf[i]; m.p as f32 + if m.kw & UNBLOCKABLE != 0 { 9.0 } else if m.kw & FLYING != 0 { 4.0 } else if m.kw & TRAMPLE != 0 { 3.0 } else { 0.0 } + if m.kw & DOUBLE != 0 { 5.0 } else { 0.0 } };
                    v(a).total_cmp(&v(b)).then(b.cmp(&a))
                });
                let Some(j) = self.choose_perm(me, "Which creature gets +X/+0?", about, false, all, best) else { self.pl[m].no_target = true; return };
                let Some(j) = self.targeted(j, me) else { return };
                let t = self.bf[j].id;
                // (the pilot taps what has nothing else to do: no mana, no attack)
                let idle = |g: &Game, id: u32| { let x = &g.bf[g.idx(id).unwrap()]; g.def(x.card).r.mana.is_empty() && !(x.types & CREATURE != 0 && g.can_attack(x)) };
                let ids = self.choose_perms(me, "Tap which artifacts? (+1/+0 for each)", about, |g| arts(g, 0), 0, 99, |g| arts(g, t).into_iter().filter(|&k| idle(g, k)).collect());
                for &id in &ids { let i = self.idx(id).unwrap(); self.bf[i].tapped = true }
                if let Some(j) = self.idx(t) { self.bf[j].tp += ids.len() as i32; say!(self, "    {} gets +{}/+0", self.def(self.bf[j].card).name, ids.len()) }
                self.refresh();
            }
            Fx::CourtCopy { name } => {
                let id = c.src.id;
                let king = self.monarch == Some(me);
                let list = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].id != id && g.bf[i].types & (ARTIFACT | ENCHANTMENT) != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                if list(self).is_empty() { return }
                let worth = |g: &Game, i: usize| { let m = &g.bf[i]; let d = g.def(m.card); if d.legendary && !m.common && m.ctrl == me || d.r.equip.as_ref().is_some_and(|q| q.aura.is_some()) { -9.0 } else { g.perm_value(i) } };
                let floor = if king { 0.5 } else { self.idx(id).map_or(99.0, |i| self.perm_value(i)) + 1.0 };
                let hint = |g: &Game| list(g).into_iter().map(|i| (worth(g, i), i)).filter(|x| x.0 > floor).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
                let Some(i) = self.choose_perm(me, if king { "Create a copy of which #?" } else { "Become a copy of which #?" }, about, true, list, hint) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                let (t, card, common, imprint) = (self.bf[i].id, self.bf[i].card, self.bf[i].common, self.bf[i].imprint);
                if king { return self.copy_token(t, me, 1, false, None, None) }
                if self.idx(id).is_none() { return }
                let also = self.db.index[name];
                self.becomes(id, card, common, imprint, false);
                if let Some(i) = self.idx(id) { self.bf[i].also = Some(also) }
                self.refresh();
            }
            Fx::Second => {
                let Some(i) = self.idx(c.it.id) else { return };
                let (o, card) = (self.bf[i].owner as usize, self.view(i).real);
                self.leave(i, How::Top);
                let l = &mut self.pl[o].library;
                let n = l.len();
                if n > 1 && l[n - 1] == card { l.swap(n - 1, n - 2) }
            }
            Fx::Amulet => {
                let hues = self.amulet_hues(me, c.src.id);
                if hues.is_empty() { return }
                const WORDS: [&str; 6] = ["White", "Blue", "Black", "Red", "Green", "Colorless"];
                let need = |g: &Game, k: u8| if k > 4 { -1 } else { g.pl[m].hand.iter().map(|&x| g.def(x).cost.c[k as usize] as i32).sum::<i32>() * 4 + (g.deck(me).colors >> k & 1) as i32 };
                let k = self.ask_by(me, "Pay which kind of mana?", about, hues.len(), |_, k| Pick::Text(WORDS[hues[k] as usize].into()), |g| (0..hues.len()).max_by_key(|&k| (need(g, hues[k]), std::cmp::Reverse(k))).unwrap());
                self.pay(me, &Game::one_of(hues[k]), None, c.src.id);
                let Some(i) = self.idx(c.src.id) else { return };
                self.bf[i].chosen = 1 << hues[k];
                let n = self.swelled(i, 1, false);
                self.bf[i].charge += n;
                if self.any.puts { self.puts(i, n, Some(me)) }
                say!(self, "    keeps one {} mana", WORDS[hues[k] as usize].to_lowercase());
            }
            Fx::Cube => {
                // (a person has tapped what is to be doubled; the pilot's lands and rocks go first)
                if !self.is_human(me) {
                    let need = |g: &Game, k: usize| g.pl[m].hand.iter().copied().chain(g.at_home(me).map(|x| x.1)).filter(|&x| g.def(x).types & LAND == 0).map(|x| g.def(x).cost.c[k] as i32).max().unwrap_or(0) - 2 * g.pl[m].pool[k];
                    for s in self.sources(me, None, c.src.id) {
                        if s.awkward() { continue }
                        self.bf[s.i].tapped = true;
                        self.prick(me, s.i);
                        let k = (0..6).filter(|&k| s.mask() >> k & 1 == 1).max_by_key(|&k| (if k < 5 { need(self, k) } else { -9 }, std::cmp::Reverse(k)));
                        if let Some(k) = k { self.pl[m].pool[k] += s.all() }
                    }
                }
                for k in 0..6 { self.pl[m].pool[k] *= 2 }
                say!(self, "    {} unspent mana", self.pl[m].pool.iter().sum::<i32>());
            }
            Fx::ExileToll => {
                // everybody chooses, in turn order, then it all goes at once
                let (mut perms, mut cards): (Vec<u32>, Vec<(u8, CardId)>) = (vec![], vec![]);
                for q in self.opps(me) {
                    let here: Vec<u32> = self.bf.iter().filter(|x| x.ctrl == q).map(|x| x.id).collect();
                    let hand = self.pl[q as usize].hand.clone();
                    if here.is_empty() && hand.is_empty() { continue }
                    let show = |_: &Game, k: usize| if k < here.len() { Pick::Perm(here[k]) } else { Pick::Hand(hand[k - here.len()]) };
                    let k = self.ask_by(q, "Exile which: a permanent, or a card from hand?", about, here.len() + hand.len(), show, |g| {
                        let p = (0..here.len()).map(|k| { let i = g.idx(here[k]).unwrap(); (if g.side(i) == q { g.perm_value(i) } else { -5.0 }, k) }).min_by(|a, b| a.0.total_cmp(&b.0));
                        let h = g.worst_card(q).map(|k| (g.want(q, hand[k]), here.len() + k));
                        match (p, h) { (Some(p), Some(h)) if h.0 < p.0 => h.1, (Some(p), _) => p.1, (None, h) => h.map_or(0, |h| h.1) }
                    });
                    if let Some(&id) = here.get(k) { perms.push(id) } else { cards.push((q, hand[k - here.len()])) }
                }
                for (q, card) in cards {
                    self.unseen(q, |g| if let Some(k) = g.pl[q as usize].hand.iter().position(|&x| x == card) { g.pl[q as usize].hand.remove(k); g.pl[q as usize].gone.push(card) });
                    say!(self, "    {} exiles {} from hand", self.name(q), self.def(card).name);
                }
                for &id in &perms { if let Some(i) = self.idx(id) { say!(self, "    {} exiles {}", self.name(self.bf[i].ctrl), self.def(self.bf[i].card).name) } }
                self.leave_together(&perms, How::Exile);
            }
            Fx::SiegeCopies => {
                let Some(i) = self.idx(c.src.id) else { return };
                let Some(&(card, _)) = self.bf[i].exiled.iter().find(|x| self.def(x.0).types & CREATURE != 0) else { return };
                let mut new = vec![];
                for q in self.opps(me) {
                    self.token_copy = Some(Some(How::Sacrifice));
                    new.push(self.enter(card, me, me, 0, true, false, Some(q)));
                }
                say!(self, "    a copy of {} attacks each opponent", self.def(card).name);
                self.greet(&new);
            }
            Fx::SiegeTake => {
                static AWAY: std::sync::LazyLock<Vec<Fx>> = std::sync::LazyLock::new(|| of(r#"[{"do":"remove","how":"exile_until","to":"it"}]"#));
                let id = c.src.id;
                let list = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].id != id && g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let n = self.opps(me).len() as f32;
                // (a copy for each opponent in every attack against the creature itself; only one legendary copy would stay)
                let gain = |g: &Game, i: usize| { let m = &g.bf[i]; let d = g.def(m.card); (0.5 * d.p as f32 + 0.6 * d.engine) * if d.legendary { 1.0 } else { n } - 0.7 * g.perm_value(i) - if g.view(i).token || g.is_commander(m) { 99.0 } else { 0.0 } };
                let hint = |g: &Game| list(g).into_iter().map(|i| (gain(g, i), i)).filter(|x| x.0 > 0.5).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
                let Some(i) = self.choose_perm(me, "Exile which creature until this leaves?", about, true, list, hint) else { return };
                c.it = self.view(i);
                self.run(&AWAY, c);
            }
            Fx::Slice { name } => {
                let q = c.that;
                let Some(i) = self.idx(c.src.id) else { return };
                if q == me || self.bf[i].ctrl != me { return }
                // (goaded it goes for another player, unless there is none)
                let hint = |g: &Game| g.opps(me).len() > 1 && g.opps(q).iter().any(|&o| o != me);
                let title = self.titled(me, || format!("Let {} have {} this turn? (It attacks somebody else.)", self.name(q), self.def(c.src.card).name));
                if !self.choose_may(me, &title, about, hint) { return self.turn_into(i, self.db.index[name]) }
                say!(self, "    {} has {} this turn", self.name(q), self.def(c.src.card).name);
                self.claim(i, q, true);
                self.bf[i].wake();
                (self.bf[i].goad, self.bf[i].goaded) = (Some(me), self.bf[i].goaded | 1 << me);
                self.named.four.spared.push(c.src.id);
                self.refresh();
            }
            Fx::HandAway | Fx::Impound | Fx::TwoOf { .. } | Fx::TapTuck => self.apply_battles(fx, c),
            Fx::AfterCombat => self.named.four.turning.push(c.src.id),
            _ => {}
        }
        let _ = yes_no;
    }
}

#[cfg(test)]
impl Game {
    pub fn dungeon_of(&self, p: u8) -> Option<String> { self.named.four.dungeon.iter().find(|x| x.0 == p).map(|x| self.def(x.1).r.rooms[x.2].name.clone()) }
    pub fn holds_initiative(&self, p: u8) -> bool { self.named.four.initiative == Some(p) }
    pub fn dungeons_done(&self, p: u8) -> usize { self.named.four.completed.iter().filter(|x| x.0 == p).count() }
    pub fn merge_for_test(&mut self, t: u32, n: &str) { let k = self.db.index[n]; let p = self.bf[self.idx(t).unwrap()].ctrl; self.mutate_onto(p, k, true, t); self.settle() }
    pub fn cannot_win(&self, p: u8) -> bool { self.cant_win(p) }
}
