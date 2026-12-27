//! Ojer Axonil and what burns with him: red damage raised to his power, the Temple he comes back as, lands that hurt when they are tapped for
//! mana, cards exiled by damage, a stop to all life gain. A child module of game.rs.
use super::*;
use crate::say;

impl Game {
    // ---- damage
    /// The power that red sources of p deal at least (Ojer Axonil), 0 without him.
    pub(crate) fn heat(&self, p: u8) -> i32 {
        if !self.any.burn { return 0 }
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.amplify).map(|m| m.p).max().unwrap_or(0)
    }
    /// n noncombat damage from this source to an opponent of its controller.
    pub(crate) fn raised(&self, src: &View, n: i32) -> i32 {
        if n > 0 && src.colors & 8 != 0 { n.max(self.heat(src.ctrl)) } else { n }
    }
    /// The same as it is dealt. An effect that prevents or moves the damage has had its turn.
    pub(super) fn raise_for(&self, src: &View, n: i32, _q: u8) -> i32 { self.raised(src, n) }
    /// Noncombat damage has been dealt, to player q or to a permanent.
    pub(super) fn burnt(&mut self, src: &View, n: i32, q: Option<u8>) {
        if src.colors & 8 != 0 { self.pl[src.ctrl as usize].seared += n }
        let Some(q) = q else { return };
        self.pl[q as usize].scorched += n;
        if q != src.ctrl && src.colors & 8 != 0 && self.heat(src.ctrl) > 0 { self.mark(src.ctrl, "burns with him") }
        if q != src.ctrl && self.pl[q as usize].life <= 0 { self.mark(src.ctrl, "burnt somebody out") }
        if q != src.ctrl { self.emit_n(Ev::Burnt, *src, q, n) }
    }
    /// The life that q has lost this turn, whatever it has gained.
    pub(super) fn life_lost(&self, q: usize) -> i32 {
        let q = &self.pl[q];
        (q.woke_at + q.gained - q.life).max(0)
    }
    /// p can't gain life.
    pub(crate) fn no_gain(&self, p: u8) -> bool {
        self.pl[p as usize].parched || self.bf.iter().any(|m| !m.blank && self.def(m.card).r.no_gain)
    }
    /// A main phase after combat begins.
    pub(super) fn after_combat(&mut self) {
        let p = self.active;
        let v = self.plain_view(self.deck(p).commander, p);
        self.emit(Ev::Main2, v, p);
        self.settle();
    }

    // ---- lands that hurt, lands that make more
    /// (at the end of `refresh`)
    pub(super) fn look_for_barbs(&mut self) {
        self.barbed = self.bf.iter().filter(|m| !m.blank && self.def(m.card).r.barbs.is_some()).count() as u8;
        self.lensed = self.bf.iter().any(|m| m.lens.is_some() && !m.blank);
    }
    /// Does tapping permanent i for mana hurt?
    pub(crate) fn pricks(&self, i: usize) -> bool {
        self.barbed > 0 && self.bf[i].types & LAND != 0 && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.barbs.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id)))
    }
    /// What deals 1 damage each for tapping these for mana.
    pub(super) fn pricks_of(&self, used: &[usize]) -> Vec<View> {
        let lands: Vec<usize> = used.iter().copied().filter(|&i| self.bf[i].types & LAND != 0).collect();
        let mut v = vec![];
        for (k, m) in self.bf.iter().enumerate() {
            let Some(f) = self.def(m.card).r.barbs.as_ref().filter(|_| !m.blank) else { continue };
            for &i in &lands { if self.fits_at(f, i, m.ctrl, m.id) { v.push(self.view(k)) } }
        }
        v
    }
    /// The same for one that was tapped otherwise than by `pay`.
    pub(super) fn prick(&mut self, p: u8, i: usize) {
        if self.barbed == 0 { return }
        for v in self.pricks_of(&[i]) { self.dmg_player(p, 1, &v, false) }
    }
    /// p has died of the lands it tapped: what it paid for never happens.
    pub(super) fn dead_of_barbs(&mut self, p: u8) -> bool {
        if self.barbed == 0 || self.pl[p as usize].life > 0 { return false }
        self.settle();
        self.over || !self.pl[p as usize].alive
    }
    /// What an Extraplanar Lens adds to this land.
    pub(crate) fn lens_mana(&self, i: usize) -> i32 {
        let m = &self.bf[i];
        if m.types & LAND == 0 { return 0 }
        self.bf.iter().filter(|l| !l.blank && l.lens == Some(m.card)).count() as i32
    }

    // ---- Opal Palace
    /// The Palace that p can tap as well as it casts its commander from the command zone: its ability costs what it makes.
    pub(super) fn palace_for(&mut self, p: u8, cost: &Cost, v: &View) -> Option<u32> {
        let id = self.bf.iter().find(|m| m.ctrl == p && !m.tapped && !m.blank && !m.moon && self.def(m.card).r.palace).map(|m| m.id)?;
        if cost.mv() == 0 || !self.can_pay(p, cost, Some(v), id) { return None }
        let about = self.idx(id).map(|i| self.bf[i].card);
        self.choose_may(p, "Cast it with Opal Palace's mana? It enters with a +1/+1 counter for each time it has been cast from the command zone.", about, |_| true).then_some(id)
    }
    pub(super) fn crowned(&mut self, p: u8, card: CardId, id: u32) {
        let Some(i) = self.idx(id) else { return };
        self.bf[i].tapped = true;
        self.prick(p, i);
        let q = &self.pl[p as usize];
        let n = if self.deck(p).partner == Some(card) { q.partner_tax } else { q.tax } / 2;
        say!(self, "    Opal Palace: {n} +1/+1 counter{} more", if n == 1 { "" } else { "s" });
        self.crown = n;
    }

    // ---- the Temple of Power
    /// Ojer Axonil has died: does he stay in the graveyard, for his own trigger to return him as a land? (Else he goes to the command zone.)
    pub(super) fn as_temple(&mut self, m: &Perm, o: u8, card: CardId) -> bool {
        if m.blank || m.copy || m.card != card || !self.def(card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Reborn { .. }))) { return false }
        let title = self.titled(o, || format!("Let {} return as a land, the Temple of Power? (Else the command zone.)", self.def(card).name));
        let stays = self.choose_may(o, &title, Some(card), |_| false);
        if stays { (self.pl[o as usize].rests, self.astray) = (true, true) }
        stays
    }
    /// How often in a round the red permanents of p deal damage to each opponent, as a rule.
    pub(crate) fn burning(&self, p: u8) -> f32 {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.burns).sum()
    }
    /// Is this what the others' burning depends on?
    pub(super) fn fuels(&self, p: u8, i: usize) -> bool {
        self.any.burn && self.bf[i].ctrl == p && self.def(self.bf[i].card).r.amplify && !self.bf[i].blank
    }

    /// Exiled with a permanent that burns it at the end of this turn (Valakut Exploration): play it now.
    pub(crate) fn smoulders(&self, e: &Playable) -> bool {
        self.any.burn && e.by != 0 && self.active_stoker(e.by)
    }
    fn active_stoker(&self, by: u32) -> bool {
        self.idx(by).is_some_and(|i| self.bf[i].ctrl == self.active && !self.bf[i].blank && self.def(self.bf[i].card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Stoke))))
    }
    fn exile_playable(&mut self, me: u8, until: u32, by: u32) -> bool {
        let Some(card) = self.pop_top(me) else { return false };
        say!(self, "    exiles {} (playable)", self.def(card).name);
        self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: me, any: false, by });
        true
    }

    pub(super) fn apply_axonil(&mut self, fx: &Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::Reborn { name } => {
                if c.src.token { return }
                let card = c.src.card;
                let at = |g: &Game, q: u8| g.pl[q as usize].gy.iter().rposition(|&x| x == card);
                let Some((q, k)) = (0..self.pl.len() as u8).map(|k| (me + k) % self.pl.len() as u8).find_map(|q| Some((q, at(self, q)?))) else { return };
                self.pl[q as usize].gy.remove(k);
                self.pl[q as usize].rests = false;
                say!(self, "    {} returns as {name}", self.def(card).name);
                self.place = Some(Place::Graveyard);
                let id = self.enter(self.db.index[name], q, q, 0, true, false, None);
                if let Some(i) = self.idx(id) { (self.bf[i].orig, self.bf[i].turned) = (Some(card), true) }
                self.mark(q, "temple");
            }
            Fx::TurnBack => if let Some(i) = self.idx(c.src.id) {
                let Some(o) = self.bf[i].orig else { return };
                say!(self, "    {} becomes {}", self.def(self.bf[i].card).name, self.def(o).name);
                (self.bf[i].card, self.bf[i].orig, self.bf[i].turned) = (o, None, false);
                self.refresh();
                self.mark(me, "awake");
            },
            Fx::Kindle => {
                let n = c.n.min(self.pl[me as usize].library.len() as i32);
                if n <= 0 { return }
                let title = self.titled(me, || format!("Exile the top {n} cards of your library? You may play them this turn."));
                if !self.choose_may(me, &title, about, |g| g.kindles(me, n)) { return }
                let until = self.turn;
                for _ in 0..n { if !self.exile_playable(me, until, 0) { break } }
            }
            Fx::Stoke => { self.exile_playable(me, u32::MAX, c.src.id); }
            Fx::Erupt => {
                let mut n = 0;
                for q in 0..self.pl.len() {
                    let (out, kept): (Vec<Playable>, Vec<Playable>) = std::mem::take(&mut self.pl[q].exile).into_iter().partition(|e| e.by == c.src.id);
                    self.pl[q].exile = kept;
                    for e in out { n += 1; self.to_gy(e.owner, e.card) }
                }
                if n == 0 { return }
                say!(self, "    {n} card{} to the graveyard", if n == 1 { "" } else { "s" });
                for q in self.opps(me) { self.dmg_player(q, n, &c.src, false) }
            }
            Fx::Sift { n } => {
                let mut top = vec![];
                for _ in 0..*n { if let Some(k) = self.pop_top(me) { top.push(k) } }
                if top.is_empty() { return }
                let k = self.choose_card(me, "Which of them may you play until the end of your next turn?", about, false, &top, |g| g.pick_card(me, &top).map(|x| x.0)).unwrap_or(0);
                let card = top.remove(k);
                say!(self, "    exiles {} (playable)", self.def(card).name);
                self.pl[me as usize].gone.extend(top);
                let n = self.pl.len() as u8;
                let until = self.turn + 1 + (1..n).map(|k| (self.active + k) % n).take_while(|&q| q != me).filter(|&q| self.pl[q as usize].alive).count() as u32;
                self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: me, any: false, by: 0 });
            }
            Fx::Bane => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & ENCHANTMENT != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let best = |g: &Game| of(g).into_iter().max_by(|&a, &b| g.bane_gain(me, a).total_cmp(&g.bane_gain(me, b)));
                let Some(i) = self.choose_perm(me, "Which enchantment? It hurts its controller unless that player sacrifices it.", about, false, of, best) else { return };
                let (id, q) = (self.bf[i].id, self.bf[i].ctrl);
                let Some(i) = self.targeted(i, me) else { return };
                let v = self.view(i);
                let title = self.titled(q, || format!("Sacrifice {}? Else it deals {} damage to you.", self.def(v.card).name, v.mv));
                if self.choose_may(q, &title, Some(v.card), |g| g.idx(id).is_some_and(|i| g.bane_gives(q, i))) {
                    if let Some(i) = self.idx(id) { self.leave(i, How::Sacrifice) }
                } else { self.dmg_player(q, v.mv, &v, false) }
            }
            Fx::Brawl => {
                let Some(id) = self.bf.iter().find(|m| m.ctrl == me && m.owner == me && m.types & CREATURE != 0 && !m.blank && self.is_commander(m)).map(|m| m.id) else { return };
                let until = self.turn;
                if !self.exile_playable(me, until, 0) { return }
                let card = self.pl[me as usize].exile.last().unwrap().card;
                let n = self.def(card).mv;
                if let Some(i) = self.idx(id) { self.bf[i].tp += n }
            }
            Fx::Parch => for q in self.opps(me) { self.pl[q as usize].parched = true },
            Fx::Imprison => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & LAND != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let same = |g: &Game, i: usize| g.bf.iter().filter(|m| m.ctrl == me && m.card == g.bf[i].card).count();
                let best = |g: &Game| of(g).into_iter().filter(|&i| same(g, i) >= 3).max_by_key(|&i| (same(g, i), g.bf[i].tapped));
                let Some(i) = self.choose_perm(me, "Exile which land? Every land of that name makes one more mana.", about, true, of, best) else { return };
                let card = self.bf[i].card;
                say!(self, "    imprints {}", self.def(card).name);
                self.leave(i, How::Exile);
                if let Some(k) = self.idx(c.src.id) { self.bf[k].lens = Some(card) }
                self.refresh();
            }
            _ => unreachable!(),
        }
    }
    /// Does the pilot exile the top n cards, to play them this turn? Not the library that it needs later, nor more than it can use.
    fn kindles(&self, p: u8, n: i32) -> bool {
        let q = &self.pl[p as usize];
        let left = q.library.len() as i32 - n;
        let open = q.exile.iter().filter(|e| e.until >= self.turn).count();
        if self.active == p && self.phase != Phase::Main2 || self.active == p && self.mana_available(p) > 0 { left >= 15 && open < 8 } else { left >= 45 && open == 0 }
    }
    /// What it does to the controller of an enchantment to lose it or take its mana value in damage.
    fn bane_gain(&self, p: u8, i: usize) -> f32 {
        let q = self.bf[i].ctrl;
        let v = self.def(self.bf[i].card).mv as f32 * 0.35;
        let g = if self.bane_gives(q, i) { self.perm_value(i).max(0.0) } else { v };
        if q == p { -g } else { g }
    }
    /// The enchantment rather than the damage?
    fn bane_gives(&self, q: u8, i: usize) -> bool {
        let (life, n) = (self.pl[q as usize].life, self.def(self.bf[i].card).mv);
        life <= n || crate::pilot::life_value(life) - crate::pilot::life_value(life - n) > self.perm_value(i).max(0.0)
    }
}

/// What a table counts for that dies before it can move again.
const SURE: f32 = 1e4;
/// Plays in one line of `fury` at most, plays that raise the power before it.
const LINE: usize = 40;
const PUMPS: usize = 4;

// ---- the pilot
impl Game {
    /// p's deck is led by Ojer Axonil.
    fn led_by_heat(&self, p: u8) -> bool { self.any.burn && self.def(self.deck(p).commander).r.amplify }
    /// An ability of a red permanent that deals damage to players, for mana or by being tapped and nothing else.
    fn burner(&self, m: &Perm, a: &Act) -> bool {
        a.zone == Zone::Battlefield && !a.sac && a.sac_f.is_none() && !a.sorcery && a.discard == 0 && !a.combat && self.def(m.card).colors & 8 != 0
            && a.fx.iter().any(|f| matches!(f, Fx::Damage { to: Sel::Opps | Sel::Players, .. } | Fx::HitPlayer { .. }))
    }
    /// The same as a play, tapped for.
    fn pings(&self, a: Action) -> bool {
        let Action::Ability(id, k, _) = a else { return false };
        self.any.burn && self.idx(id).is_some_and(|i| self.act_at(i, k).is_some_and(|a| a.tap && self.burner(&self.bf[i], a)))
    }
    /// Without Ojer Axonil nobody is pinged before the last moment: he may come, and what untaps the creature doesn't find it untapped (`own_window`).
    pub(crate) fn ping_later(&self, a: Action) -> bool {
        let Action::Ability(id, ..) = a else { return false };
        self.pings(a) && self.idx(id).is_some_and(|i| self.led_by_heat(self.bf[i].ctrl) && self.heat(self.bf[i].ctrl) == 0)
    }
    /// Does something of p's untap itself as p casts a spell?
    pub(crate) fn untaps_itself(&self, p: u8) -> bool {
        self.led_by_heat(p) && self.bf.iter().any(|m| m.ctrl == p && !m.blank && !m.tapped && self.def(m.card).r.burns > 0.0 && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Cast && matches!(t.fx.first(), Some(Fx::Untap { .. } | Fx::May { .. }))))
    }
    /// p's abilities that burn, used while Ojer Axonil still lives.
    pub(super) fn last_burns(&self, p: u8, doomed: &[u32]) -> Vec<Action> {
        if !self.any.burn || !doomed.iter().any(|&x| self.idx(x).is_some_and(|i| self.fuels(p, i))) { return vec![] }
        let mut v = vec![];
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            for (k, a) in self.acts(m).iter().enumerate() {
                let act = Action::Ability(m.id, k as u8, 0);
                if self.burner(m, a) && self.legal(p, act) { v.push(act) }
            }
        }
        v
    }
    /// Pings come after whatever makes them stronger, but before what counts the damage dealt.
    pub(crate) fn pings_last(&self, p: u8, r: &mut Vec<(f32, Action)>, floor: f32) {
        if !self.led_by_heat(p) || self.heat(p) == 0 || !r.first().is_some_and(|x| self.pings(x.1)) { return }
        if !r.iter().any(|x| x.0 > floor && !self.pings(x.1)) || self.counts_damage(p) { return }
        r.sort_by_key(|x| self.pings(x.1));
    }
    fn counts_damage(&self, p: u8) -> bool {
        let counts = |r: &Rules| matches!(r.less_self, Some(Num::Scorched)) || r.trig.iter().any(|t| t.on == Ev::Burnt);
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && counts(&self.def(m.card).r)) || self.pl[p as usize].hand.iter().any(|&c| matches!(self.def(c).r.less_self, Some(Num::Scorched)))
    }
    /// Ojer Axonil comes before the land that then burns for four, and so does an Aura on him.
    pub(crate) fn heat_first(&self, p: u8) -> Option<Action> {
        if !self.led_by_heat(p) { return None }
        let grows = |m: &Perm| m.ctrl == p && !m.blank && self.def(m.card).r.burns > 0.0 && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Enter && t.f.0.iter().any(|f| f.types & LAND != 0));
        let a = Action::Cast(From::Cmd, 1);
        if !self.bf.iter().any(grows) { return None }
        let heat = self.heat(p);
        if heat == 0 { return self.legal(p, a).then_some(a) }
        self.pumps(p).into_iter().filter(|a| a.cast().and_then(|(f, _)| self.from_card(p, f)).is_some_and(|c| self.def(c).r.stat.iter().any(|_| true) && self.def(c).types & (INSTANT | SORCERY) == 0)).find(|&a| {
            let mut g = self.probe();
            g.act(p, a);
            g.settle();
            g.heat(p) > heat
        })
    }

    // ---- everything at once
    /// The life that p's opponents have left, no player's counted below nothing.
    fn others_life(&self, p: u8) -> i32 { (0..self.pl.len()).filter(|&q| q != p as usize && self.pl[q].alive).map(|q| self.pl[q].life.max(0)).sum() }
    /// How much each opponent can be burnt for this turn, generously: is it worth looking?
    fn plausible(&self, p: u8) -> bool {
        let q = &self.pl[p as usize];
        let ready = q.cmd_zone && self.legal(p, Action::Cast(From::Cmd, 1));
        let heat = self.heat(p).max(if ready { self.def(self.deck(p).commander).p } else { 0 });
        let mana = self.mana_available(p);
        let plays = mana.min(q.hand.len() as i32 + 1 + q.exile.len() as i32);
        let mut events = 0;
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            let r = &self.def(m.card).r;
            if r.burns <= 0.0 { continue }
            for a in self.acts(m).iter().filter(|a| self.burner(m, a)) { events += if a.tap { self.fresh(m) as i32 * (1 + plays) } else { mana / a.cost.mv().max(1) } }
            if r.trig.iter().any(|t| matches!(t.on, Ev::Cast | Ev::Enter)) { events += plays + 1 }
        }
        for &c in &q.hand {
            let r = &self.def(c).r;
            if r.burns > 0.0 { events += 2 }
            if self.def(c).types & (INSTANT | SORCERY) != 0 { events += 1 + 2 * (r.pick_one.len() > 1) as i32 }
        }
        let low = self.opps(p).into_iter().map(|q| self.pl[q as usize].life).min().unwrap_or(0);
        events * (heat.max(1) + 4) >= low
    }
    /// The first play of the best line of burning this turn, if that is better than what the pilot would do (`r`: its plays and what they gain).
    /// First what raises his power, then whatever deals the most damage for its mana, until nothing is left. A line that ends the game is always taken.
    pub(crate) fn fury(&self, p: u8, r: &[(f32, Action)]) -> Option<Action> {
        if self.depth > 0 || self.playout || !self.led_by_heat(p) || self.active != p || self.phase == Phase::Combat || self.bf.len() > 90 { return None }
        let deadly = self.plausible(p);
        if !deadly && (self.heat(p) == 0 || self.burning(p) == 0.0) { return None }
        let w = self.weights(p);
        let base = self.score(p, &w);
        let gain = |c: CardId| r.iter().filter(|x| x.1.cast().and_then(|(f, _)| self.from_card(p, f)) == Some(c)).map(|x| x.0).fold(0.0, f32::max);
        let worth = |end: &Game| if !end.pl[p as usize].alive { f32::MIN } else if end.over { 1e6 } else { end.score(p, &w) - base + end.still_buys(p, &gain) };
        let mut top: Option<(f32, Action)> = None;
        let mut start = self.probe();
        let mut first = None;
        for k in 0..=PUMPS {
            let (end, line) = start.burn_down(p);
            if let Some(a) = first.or(line.first().copied()) {
                let v = worth(&end);
                if v >= 1e6 { return Some(a) }
                if top.is_none_or(|t| v > t.0) { top = Some((v, a)) }
            }
            if k == PUMPS { break }
            // the play that raises his power the most, cheapest first
            let (heat, mana) = (start.heat(p), start.mana_available(p));
            let next = start.pumps(p).into_iter().filter_map(|a| {
                let mut g = start.probe();
                g.act(p, a);
                g.settle();
                // (an Equipment has to be put on as well)
                if g.heat(p) == heat { if let Some(e) = g.dressing(p) { g.act(p, e); g.settle() } }
                let (up, paid) = (g.heat(p) - heat, (mana - g.mana_available(p)).max(0));
                (up > 0 && g.pl[p as usize].alive && !g.over).then_some((up as f32 / (paid as f32 + 0.5), a, g))
            }).max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, a, g)) = next else { break };
            first = first.or(Some(a));
            start = g;
        }
        let (v, a) = top?;
        let best = r.first().filter(|x| x.0 > 0.0);
        // what the pilot would do instead, and then all the burning that is left
        let other = match best {
            Some(&(_, b)) => { let mut g = self.probe(); g.act(p, b); g.settle(); let v = if g.over { worth(&g) } else { worth(&g.burn_down(p).0) }; v.max(0.0) }
            None => 0.0,
        };
        (v > other + 0.5).then_some(a)
    }
    /// The Equipment that came last, on Ojer Axonil.
    fn dressing(&self, p: u8) -> Option<Action> {
        let lead = self.bf.iter().find(|m| m.ctrl == p && !m.blank && self.def(m.card).r.amplify)?.id;
        let e = self.bf.iter().filter(|m| m.ctrl == p && m.attached == 0 && self.def(m.card).r.equip.as_ref().is_some_and(|q| q.aura.is_none())).last()?.id;
        Some(Action::Equip(e, lead)).filter(|&a| self.legal(p, a))
    }
    /// Plays that may raise Ojer Axonil's power, or bring him.
    fn pumps(&self, p: u8) -> Vec<Action> {
        let mut v = self.actions(p, false);
        let lead = self.bf.iter().find(|m| m.ctrl == p && !m.blank && self.def(m.card).r.amplify).map(|m| m.id);
        v.retain(|&a| match a {
            Action::Equip(_, t) => lead == Some(t),
            Action::Ability(id, k, _) => self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| matches!(a.fx.first(), Some(Fx::Pump { .. } | Fx::Deify | Fx::TurnBack))),
            Action::Cast(From::Cmd, _) => lead.is_none(),
            Action::Cast(f, _) => self.from_card(p, f).is_some_and(|c| { let r = &self.def(c).r; r.equip.is_some() || r.spell.iter().any(|f| matches!(f, Fx::DoublePower | Fx::Pump { .. })) || r.stat.iter().any(|s| matches!(s.p, Num::Lit(1..))) }),
            _ => false,
        });
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            for (k, a) in self.acts(m).iter().enumerate() {
                let act = Action::Ability(m.id, k as u8, 0);
                if a.combat && matches!(a.fx.first(), Some(Fx::Pump { .. })) && self.legal(p, act) { v.push(act) }
            }
        }
        v
    }
    /// The score with those out who die in their next upkeep or draw step, before they can do much about it (Sulfuric Vortex, Roiling Vortex, Razorkin Needlehead).
    pub(crate) fn dusk(&self, p: u8, w: &[f32; 4]) -> Option<f32> {
        let mine = |m: &&Perm| m.ctrl == p && !m.blank && self.def(m.card).r.burns > 0.0;
        if self.bf.iter().filter(mine).all(|m| !self.def(m.card).r.trig.iter().any(|t| matches!(t.on, Ev::AnyUpkeep | Ev::Draw))) { return None }
        let mut g = None;
        for q in self.opps(p) {
            let life = self.pl[q as usize].life;
            if q == self.active || life > 24 || self.shielded(q) || self.any.gifts && self.unlosing(q) { continue }
            let n: i32 = (0..self.bf.len()).filter(|&i| mine(&&self.bf[i])).map(|i| {
                let c = self.ctx(p, self.view(i));
                self.def(self.bf[i].card).r.trig.iter().filter(|t| matches!(t.on, Ev::AnyUpkeep | Ev::Draw)).flat_map(|t| &t.fx).map(|f| match f {
                    Fx::Damage { n: n @ Num::Lit(_), to: Sel::ThatPlayer, .. } => self.raised(&c.src, self.num(n, &c)),
                    _ => 0,
                }).sum::<i32>()
            }).sum();
            if n >= life { g.get_or_insert_with(|| self.probe()).pl[q as usize].life = 0 }
        }
        let mut g = g?;
        g.settle();
        // (somebody who can't lose)
        if !g.over && g.opps(p).iter().any(|&q| g.pl[q as usize].life <= 0) { return None }
        Some(if g.over { SURE } else { g.score(p, w) })
    }
    /// The Temple of Power turns back this turn: the first play on the way there, the cheapest four damage first. What burns afterwards burns with his power.
    pub(crate) fn awaken(&self, p: u8) -> Option<Action> {
        if self.depth > 0 || self.playout || !self.led_by_heat(p) || self.active != p || self.phase == Phase::Combat || self.heat(p) > 0 { return None }
        let (id, k) = self.bf.iter().filter(|m| m.ctrl == p && !m.tapped && !m.blank).find_map(|m| self.acts(m).iter().position(|a| matches!(a.fx.first(), Some(Fx::TurnBack))).map(|k| (m.id, k)))?;
        let turn = Action::Ability(id, k as u8, 0);
        let (mut g, mut first) = (self.probe(), None);
        for _ in 0..8 {
            if g.legal(p, turn) { return first.or(Some(turn)) }
            let (dealt, mana) = (g.pl[p as usize].seared, g.mana_available(p));
            if mana < 4 { return None }
            let mut best: Option<(f32, Action, Game)> = None;
            for a in g.actions(p, false) {
                if matches!(a, Action::Equip(..) | Action::Pass) || g.shy(a) { continue }
                let mut h = g.probe();
                h.act(p, a);
                h.settle();
                let (hit, left) = (h.pl[p as usize].seared - dealt, h.mana_available(p));
                // (three to turn it back, and what the Temple itself would have made)
                if hit <= 0 || !h.pl[p as usize].alive || left < 4 && !h.over && !h.legal(p, turn) || h.idx(id).is_none_or(|i| h.bf[i].tapped) { continue }
                let v = hit.min(4 - dealt.min(3)) as f32 / ((mana - left).max(0) as f32 + 0.3);
                if best.as_ref().is_none_or(|b| v > b.0) { best = Some((v, a, h)) }
            }
            let (_, a, h) = best?;
            first = first.or(Some(a));
            g = h;
        }
        None
    }
    /// On a copy: everything that deals damage, the most for its mana first. The end, and the way there.
    fn burn_down(&self, p: u8) -> (Game, Vec<Action>) {
        let mut g = self.probe();
        let mut line = vec![];
        while line.len() < LINE && !g.over && g.pl[p as usize].alive {
            let (life, mana) = (g.others_life(p), g.mana_available(p));
            let mut acts = g.actions(p, false);
            acts.retain(|&a| !matches!(a, Action::Equip(..) | Action::Pass) && !g.shy(a));
            acts.extend(g.pick_land(p).map(Action::Land));
            // (pings one by one, equal ones are equally good)
            if let Some(&a) = acts.iter().find(|&&a| g.pings(a) && g.free(a)) { acts = vec![a] }
            let mut best: Option<(f32, Action, Game)> = None;
            for a in acts {
                let mut h = g.probe();
                h.act(p, a);
                h.settle();
                if !h.pl[p as usize].alive { continue }
                let hit = life - h.others_life(p);
                let v = if h.over { 1e6 } else { hit as f32 / ((mana - h.mana_available(p)).max(0) as f32 + 0.3) };
                if hit > 0 && best.as_ref().is_none_or(|b| v > b.0) { best = Some((v, a, h)) }
            }
            let Some((_, a, h)) = best else { break };
            line.push(a);
            g = h;
        }
        (g, line)
    }
    fn free(&self, a: Action) -> bool {
        let Action::Ability(id, k, _) = a else { return false };
        self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| a.cost.mv() == 0)
    }
    /// A play that can do no damage at all: not tried.
    fn shy(&self, a: Action) -> bool {
        match a {
            Action::Ability(id, k, _) => self.idx(id).is_none_or(|i| self.act_at(i, k).is_none_or(|a| !self.burner(&self.bf[i], a))),
            Action::Cycle(_) => true,
            _ => false
        }
    }
}
