//! Ojer Axonil and what burns with him: red damage raised to his power, the Temple he comes back as, lands that hurt when they are tapped for
//! mana, cards exiled by damage, a stop to all life gain. A child module of game.rs.
use super::*;
use crate::human::Pick;
use crate::pilot::Target;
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
        self.pl[p as usize].parched || self.bf.iter().any(|m| !m.blank && { let r = &self.def(m.card).r; r.no_gain || r.no_gain_opps && m.ctrl != p || r.no_gain_marked && m.mark == Some(p) })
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
        // --- named5
        if self.any.named && self.bf[i].types & LAND != 0 { self.toll_lands(p) }
        if self.barbed == 0 { return }
        for v in self.pricks_of(&[i]) { self.dmg_player(p, 1, &v, false) }
    }
    /// The damage that lands do to p if it pays this.
    pub(crate) fn toll(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> i32 {
        if self.barbed == 0 || cost.mv() == 0 { return 0 }
        let Some(Paid { used, .. }) = self.plan(p, cost, spell, skip, true) else { return 0 };
        self.pricks_of(&used).iter().map(|v| if v.ctrl == p { 1 } else { self.raised(v, 1) }).sum()
    }
    /// The same in the pilot's points: what that life is worth to p.
    pub(crate) fn toll_worth(&self, p: u8, cost: &Cost, spell: Option<&View>) -> f32 {
        if self.barbed == 0 { return 0.0 }
        let l = self.pl[p as usize].life;
        crate::pilot::life_value(l) - crate::pilot::life_value(l - self.toll(p, cost, spell, 0))
    }
    /// What it costs q in life to counter this spell, in points.
    pub(crate) fn answer_toll(&self, q: u8, p: u8, card: CardId, x: i32) -> f32 {
        let v = self.spell_view(card, p, x, false);
        let Some(h) = self.counterspell(q, p, &v) else { return 0.0 };
        let c = self.pl[q as usize].hand[h];
        self.toll_worth(q, &self.spell_cost(q, c, From::Hand(h), self.dear_enough(q, p, &v, h).unwrap_or(0)), Some(&self.card_view(c, q)))
    }
    /// It would never get what it pays for: the damage comes first. No pilot does that; a person may.
    pub(super) fn dies_of_paying(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> bool {
        let life = self.pl[p as usize].life;
        // (most of the time it isn't even close)
        if life > 60 || self.is_human(p) || self.seated == Some(p) || self.shielded(p) { return false }
        life <= self.toll(p, cost, spell, skip) && !self.cant_be_out(p)
    }
    /// A creature that is tapped to help cast this spell, not for mana.
    pub(super) fn convokes(&self, i: usize, spell: Option<&View>) -> bool {
        let m = &self.bf[i];
        let lent = |v: &View, of: fn(&Rules) -> &Option<Filter>| self.any.loans && self.lent_way(m.ctrl, v, of);
        // --- named5
        let next = self.any.named && self.named.fifth.convoke >> (m.ctrl & 7) & 1 == 1;
        (self.def(m.card).r.mana.is_empty() || m.types & CREATURE != 0 && m.sick) && spell.is_some_and(|v| v.id == 0
            && (m.types & CREATURE != 0 && (self.def(v.card).r.convoke || next || lent(v, |r| &r.lend_convoke)) || m.types & ARTIFACT != 0 && (self.def(v.card).r.improvise || lent(v, |r| &r.lend_improvise))))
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
    /// Its mana is part of what the commander is paid with.
    pub(super) fn tap_palace(&mut self, p: u8, id: u32) {
        let Some(i) = self.idx(id) else { return };
        self.bf[i].tapped = true;
        self.prick(p, i);
    }
    pub(super) fn crowned(&mut self, p: u8, card: CardId) {
        let q = &self.pl[p as usize];
        let n = if self.deck(p).partner == Some(card) { q.partner_tax } else { q.tax } / 2;
        say!(self, "    Opal Palace: {n} +1/+1 counter{} more", if n == 1 { "" } else { "s" });
        self.crown = n;
    }

    // ---- the Temple of Power
    /// Ojer Axonil has died: does he stay in the graveyard, for his own trigger to return him as a land? (Else he goes to the command zone.)
    pub(super) fn as_temple(&mut self, m: &Perm, o: u8, card: CardId) -> bool {
        if m.blank || m.copy || m.card != card || !self.def(card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Reborn { .. } | Fx::Arise { .. }))) { return false }
        let title = self.titled(o, || format!("Let {} return as a land, the {}? (Else the command zone.)", self.def(card).name, self.other_side(card)));
        // --- staples (Ojer Taq: three creatures have to attack before it turns back)
        let hint = |g: &Game| if /* --- names4 */ g.arises(card) { true } else if g.def(card).r.amplify { g.temple_first(o) } else { g.pl[o as usize].tax >= TEMPLE_TAX && g.creatures_of(o).len() >= 4 };
        let stays = self.choose_may(o, &title, Some(card), hint);
        if stays { (self.pl[o as usize].rests, self.astray) = (true, true) }
        stays
    }
    /// The Temple of Power as the better way back: only when the commander tax has grown to {4} or more (the owner's rule), and then only if red sources
    /// can deal four damage in a turn without him, {2}{R} is there as well and he couldn't simply be cast again.
    pub(crate) fn temple_first(&self, p: u8) -> bool {
        let q = &self.pl[p as usize];
        if q.tax < TEMPLE_TAX { return false }
        let mana: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p).map(|i| self.mana_at(i)).sum();
        let hits = |fx: &[Fx]| fx.iter().map(|f| match f { Fx::Damage { n: Num::Lit(n), to: Sel::Opps | Sel::Players, .. } => *n, Fx::Damage { n: Num::Lit(n), .. } => (*n).min(1), _ => 0 }).sum::<i32>();
        // (what is in hand, paid for with the mana that turning it back leaves)
        let hand = q.hand.iter().map(|&c| self.def(c)).filter(|d| d.colors & 8 != 0 && d.mv <= mana - 3).map(|d| hits(&d.r.spell).max(d.r.pick_one.iter().map(|m| hits(m)).max().unwrap_or(0))).max().unwrap_or(0);
        let n = self.opps(p).len() as f32;
        let back = self.def(self.deck(p).commander).mv + q.tax;
        mana >= 3 && (self.burning(p) + hand as f32) * n >= 4.0 && mana < back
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
                // (a clone has no other side: it stays where it is, 701.28c)
                if c.src.real != c.src.card { return }
                let card = c.src.card;
                let at = |g: &Game, q: u8| g.pl[q as usize].gy.iter().rposition(|&x| x == card);
                let Some((q, k)) = (0..self.pl.len() as u8).map(|k| (me + k) % self.pl.len() as u8).find_map(|q| Some((q, at(self, q)?))) else { return };
                self.pl[q as usize].gy.remove(k);
                self.pl[q as usize].rests = false;
                say!(self, "    {} returns as {name}", self.def(card).name);
                self.place = Some(Place::Graveyard);
                self.back_of = Some(card);
                let id = self.enter(self.db.index[name], q, q, 0, true, false, None);
                if let Some(i) = self.idx(id) { (self.bf[i].orig, self.bf[i].turned) = (Some(card), true) }
                self.mark(q, "temple");
            }
            Fx::TurnBack => if let Some(i) = self.idx(c.src.id) {
                // (what has become a copy of the Temple for good, by Mirrorform, stays one: it has no other face to turn to)
                let Some(o) = self.bf[i].orig.filter(|_| !self.bf[i].stays) else { return };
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
            Fx::Sift { n, now } => {
                let mut top = vec![];
                for _ in 0..*n { if let Some(k) = self.pop_top(me) { top.push(k) } }
                if top.is_empty() { return }
                let k = self.choose_card(me, "Which of them may you play until the end of your next turn?", about, false, &top, |g| g.pick_card(me, &top).map(|x| x.0)).unwrap_or(0);
                let card = top.remove(k);
                say!(self, "    exiles {} (playable)", self.def(card).name);
                self.pl[me as usize].gone.extend(top);
                let n = self.pl.len() as u8;
                let until = if *now { self.turn } else { self.turn + 1 } + if *now { 0 } else { 1 } * (1..n).map(|k| (self.active + k) % n).take_while(|&q| q != me).filter(|&q| self.pl[q as usize].alive).count() as u32;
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
                // (one that can't be sacrificed saves nobody)
                let gives = self.sacrificable(i) && self.choose_may(q, &title, Some(v.card), |g| g.idx(id).is_some_and(|i| g.bane_gives(q, i)));
                if gives && self.idx(id).is_none_or(|i| self.sacrificed(i)) {} else { self.dmg_player(q, v.mv, &v, false) }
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

/// The commander tax from which on Ojer Axonil may come back as the Temple of Power.
pub(crate) const TEMPLE_TAX: i32 = 4;
/// What a table counts for that dies before it can move again.
const SURE: f32 = 1e4;
/// Plays in one line of `fury` at most, plays that raise the power before it.
const LINE: usize = 40;
const PUMPS: usize = 4;

// ---- the pilot
impl Game {
    /// p's deck is led by Ojer Axonil.
    pub(crate) fn led_by_heat(&self, p: u8) -> bool { self.any.burn && self.def(self.deck(p).commander).r.amplify }
    /// An ability of a red permanent that deals damage to players, for mana or by being tapped and nothing else.
    pub(crate) fn burner(&self, m: &Perm, a: &Act) -> bool { self.burns_by(m.card, a) }
    fn burns_by(&self, card: CardId, a: &Act) -> bool {
        a.zone == Zone::Battlefield && !a.sac && a.sac_f.is_none() && !a.sorcery && a.discard == 0 && !a.fights() && self.def(card).colors & 8 != 0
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
    /// A red creature of p's that burns by being tapped, for nothing else: it needs no mana to be used in the last end step.
    pub(crate) fn free_burn(&self, p: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.fresh(m) && self.acts(m).iter().any(|a| a.tap && a.cost.mv() == 0 && self.burner(m, a)))
    }
    /// What the life of p's opponents counts for against a deck that burns them all out at once, besides what it is worth to them: every point of it has to go,
    /// and whoever can be finished is.
    pub(crate) fn embers(&self, p: u8) -> f32 {
        if !self.led_by_heat(p) { return 0.0 }
        self.opps(p).into_iter().map(|q| 2.0 + 0.07 * self.pl[q as usize].life.clamp(0, 60) as f32).sum()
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
    pub(crate) fn heat_first(&self, p: u8, land: From) -> Option<Action> {
        if !self.led_by_heat(p) { return None }
        let grows = |m: &Perm| m.ctrl == p && !m.blank && self.def(m.card).r.burns > 0.0 && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Enter && t.f.0.iter().any(|f| f.types & LAND != 0));
        if !self.bf.iter().any(grows) { return None }
        let heat = self.heat(p);
        if heat == 0 { return self.calls(p) }
        // (the line as a whole first: an Equipment to put on, a doubled power, and the land last)
        let mut r = self.ranked(p, self.actions(p, false));
        r.insert(0, (1.0, Action::Land(land)));
        if let Some(a) = self.fury(p, &r).filter(|a| !matches!(a, Action::Land(_))) { return Some(a) }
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
        let ready = self.heat(p) == 0 && self.calls(p).is_some();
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
            // (Pyrohemia with the mana that is left)
            for a in r.act.iter().filter(|a| !a.tap && self.burns_by(c, a)) { events += (mana - self.def(c).mv).max(0) / a.cost.mv().max(1) }
            if self.def(c).types & (INSTANT | SORCERY) != 0 { events += 1 + 2 * (r.pick_one.len() > 1) as i32 }
        }
        let low = self.opps(p).into_iter().map(|q| self.pl[q as usize].life).min().unwrap_or(0);
        let fists: i32 = if self.attack_ahead() { self.bf.iter().filter(|m| m.ctrl == p && self.can_attack(m)).map(|m| m.p.max(0)).sum() } else { 0 };
        events * (heat.max(1) + 4) + fists >= low
    }
    /// The first play of the best line of burning this turn, if that is better than what the pilot would do (`r`: its plays and what they gain).
    /// First what raises his power, then whatever deals the most damage for its mana, until nothing is left, then the attack if that takes out whom the
    /// burning hasn't. The same after an engine from hand (`kindlers`). A line that ends the game is always taken.
    pub(crate) fn fury(&self, p: u8, r: &[(f32, Action)]) -> Option<Action> {
        if self.depth > 0 || self.playout || !self.led_by_heat(p) || self.active != p || self.phase == Phase::Combat || self.bf.len() > 90 { return None }
        let deadly = self.plausible(p);
        if !deadly && (self.heat(p) == 0 || self.burning(p) == 0.0) { return None }
        let w = self.weights(p);
        let base = self.score(p, &w);
        let gain = |c: CardId| r.iter().filter(|x| x.1.cast().and_then(|(f, _)| self.from_card(p, f)) == Some(c)).map(|x| x.0).fold(0.0, f32::max);
        // (mana kept for Bolt Bend: what it is worth, lost with a line that spends it)
        let worth = |end: &Game| if !end.pl[p as usize].alive { f32::MIN } else if end.over { 1e6 } else { end.score(p, &w) - base + end.still_buys(p, &gain) - self.laid_bare(p, end) + self.laid_on(p, end) };
        let ways: &[bool] = if self.holds_bend(p) { &[false, true] } else { &[false] };
        let mut top: Option<(f32, Action)> = None;
        let mut starts: Vec<(Option<Action>, Game)> = vec![(None, self.probe())];
        for a in self.kindlers(p) {
            let mut g = self.probe();
            g.act(p, a);
            g.settle();
            if g.over && g.pl[p as usize].alive { return Some(a) }
            if g.pl[p as usize].alive { starts.push((Some(a), g)) }
        }
        for (mut first, mut start) in starts {
            for _ in 0..=if deadly { 2 * PUMPS } else { PUMPS } {
                for &keep in ways {
                    let (end, line) = start.burn_down(p, keep);
                    if let Some(a) = first.or(line.first().copied()) {
                        let v = worth(&end).max(if end.over { f32::MIN } else { end.finish(p, keep).map_or(f32::MIN, |g| worth(&g)) });
                        if v >= 1e6 { return Some(a) }
                        if top.is_none_or(|t| v > t.0) { top = Some((v, a)) }
                    }
                }
                // the play that raises his power the most, cheapest first
                let Some((a, g)) = start.stronger(p) else { break };
                first = first.or(Some(a));
                start = g;
            }
        }
        let (v, a) = top?;
        let best = r.first().filter(|x| x.0 > 0.0);
        // what the pilot would do instead, and then all the burning that is left
        let ends = |g: Game| if g.over { worth(&g) } else { ways.iter().map(|&keep| { let g = g.burn_down(p, keep).0; worth(&g).max(if g.over { f32::MIN } else { g.finish(p, keep).map_or(f32::MIN, |g| worth(&g)) }) }).fold(f32::MIN, f32::max) };
        let other = match best {
            Some(&(_, b)) => { let mut g = self.probe(); g.act(p, b); g.settle(); ends(g).max(0.0) }
            None => 0.0,
        };
        (v > other + 0.5).then_some(a)
    }
    /// The next play that raises his power (or brings him), and the position after it.
    fn stronger(&self, p: u8) -> Option<(Action, Game)> {
        let (heat, mana) = (self.heat(p), self.mana_available(p));
        let doubles = |g: &Game| g.pumps(p).into_iter().any(|a| a.cast().and_then(|(f, _)| g.from_card(p, f)).is_some_and(|c| g.def(c).r.spell.iter().any(|f| matches!(f, Fx::DoublePower))));
        self.pumps(p).into_iter().filter_map(|a| {
            let mut g = self.probe();
            g.act(p, a);
            g.settle();
            // (an Equipment has to be put on as well, and an Aura's ability to be used)
            if g.heat(p) == heat { if let Some(e) = g.dressing(p) { g.act(p, e); g.settle() } }
            let (up, paid) = (g.heat(p) - heat, (mana - g.mana_available(p)).max(0));
            // (what doubles his power comes after what else can be paid for with it)
            let twice = a.cast().and_then(|(f, _)| self.from_card(p, f)).is_some_and(|c| self.def(c).r.spell.iter().any(|f| matches!(f, Fx::DoublePower)));
            let after = !twice && doubles(&g);
            (up > 0 && g.pl[p as usize].alive && !g.over).then_some((up as f32 / (paid as f32 + 0.5) + if after { 1000.0 } else { 0.0 }, a, g))
        }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, a, g)| (a, g))
    }
    /// Permanents in hand that do no damage as they come, but turn mana or damage into more of it: Pyrohemia, Virtue of Courage.
    fn kindlers(&self, p: u8) -> Vec<Action> {
        let mut seen: Vec<CardId> = vec![];
        let mut v = self.actions(p, false);
        v.retain(|a| a.cast().and_then(|(f, x)| self.from_card(p, f).filter(|_| x != HALF)).is_some_and(|c| {
            let d = self.def(c);
            d.types & PERMANENT != 0 && !seen.contains(&c) && (d.r.trig.iter().any(|t| t.on == Ev::Burnt) || d.r.burns > 0.0 && d.r.act.iter().any(|a| !a.tap && self.burns_by(c, a))) && { seen.push(c); true }
        }));
        v
    }
    /// Attacks that take out a player who has little life left: everything at one of them, or as much as it takes at each, the weakest first.
    pub(crate) fn last_blows(&self, p: u8) -> Vec<Vec<(u32, u8)>> {
        let mut mine: Vec<(i32, u32)> = self.bf.iter().filter(|m| m.ctrl == p && m.p > 0 && self.can_attack(m)).map(|m| (m.p, m.id)).collect();
        let all: i32 = mine.iter().map(|m| m.0).sum();
        let mut weak: Vec<(i32, u8)> = self.opps(p).into_iter().filter(|&q| !self.shielded(q)).map(|q| (self.pl[q as usize].life, q)).filter(|x| x.0 <= all).collect();
        weak.sort();
        let mut out: Vec<Vec<(u32, u8)>> = weak.iter().map(|&(_, q)| mine.iter().map(|m| (m.1, q)).collect()).collect();
        if weak.len() > 1 && mine.len() > 1 {
            // (past as many blockers as there are)
            mine.sort_by_key(|m| std::cmp::Reverse(m.0));
            let mut o = vec![];
            for (life, q) in weak {
                let walls = self.bf.iter().filter(|b| b.ctrl == q && b.types & CREATURE != 0 && !b.tapped).count();
                let k = (walls + 1..=mine.len()).find(|&k| mine[walls..k].iter().map(|m| m.0).sum::<i32>() >= life);
                if let Some(k) = k { o.extend(mine.drain(..k).map(|m| (m.1, q))) }
            }
            if !o.is_empty() { out.push(o) }
        }
        out
    }
    /// On a copy: the attack after the burning, if it takes somebody out, and what burns after it (Neheb's mana).
    fn finish(&self, p: u8, keep: bool) -> Option<Game> {
        if !self.attack_ahead() { return None }
        let w = self.weights(p);
        self.last_blows(p).into_iter().filter_map(|o| {
            let mut g = self.probe();
            g.phase = Phase::Combat;
            g.combat(&o);
            g.settle();
            if !g.pl[p as usize].alive || !g.over && !o.iter().any(|x| !g.pl[x.1 as usize].alive) { return None }
            if !g.over && g.pl[p as usize].alive {
                g.phase = Phase::Main2;
                if self.db.hot.iter().any(|h| h.trig_mask & 1 << Ev::Main2 as u32 != 0) { g.after_combat() }
                g = g.burn_down(p, keep).0;
            }
            Some((if g.over { 1e6 } else { g.score(p, &w) }, g))
        }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }
    /// The Equipment that came last, on Ojer Axonil; or the ability that an Aura has just given him.
    fn dressing(&self, p: u8) -> Option<Action> {
        let lead = self.bf.iter().find(|m| m.ctrl == p && !m.blank && self.def(m.card).r.amplify)?.id;
        let e = self.bf.iter().filter(|m| m.ctrl == p && m.attached == 0 && self.def(m.card).r.equip.as_ref().is_some_and(|q| q.aura.is_none())).last().map(|m| m.id);
        let e = e.map(|e| Action::Equip(e, lead)).filter(|&a| self.legal(p, a));
        e.or_else(|| self.bf.iter().rev().filter(|m| m.ctrl == p && m.attached == lead && !m.blank).find_map(|m| {
            let k = self.acts(m).iter().position(|a| matches!(a.fx.first(), Some(Fx::Pump { .. })))?;
            Some(Action::Ability(m.id, k as u8, 0)).filter(|&a| self.legal(p, a))
        }))
    }
    /// The play that brings Ojer Axonil: from the command zone, or from hand if he was returned there.
    fn calls(&self, p: u8) -> Option<Action> {
        let q = &self.pl[p as usize];
        let in_hand = (0..q.hand.len()).filter(|&k| self.def(q.hand[k]).r.amplify).map(|k| Action::Cast(From::Hand(k), 0));
        in_hand.chain([Action::Cast(From::Cmd, 1)].into_iter().filter(|_| q.cmd_zone && self.def(self.deck(p).commander).r.amplify)).find(|&a| self.legal(p, a))
    }
    /// Plays that may raise Ojer Axonil's power, or bring him.
    fn pumps(&self, p: u8) -> Vec<Action> {
        let mut v = self.actions(p, false);
        let lead = self.bf.iter().find(|m| m.ctrl == p && !m.blank && self.def(m.card).r.amplify).map(|m| m.id);
        v.retain(|&a| match a {
            Action::Equip(_, t) => lead == Some(t),
            Action::Ability(id, k, _) => self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| matches!(a.fx.first(), Some(Fx::Pump { .. } | Fx::Deify | Fx::TurnBack))),
            Action::Cast(f, _) if self.from_card(p, f).is_some_and(|c| self.def(c).r.amplify) => lead.is_none(),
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
            if q == self.active || life > 24 || self.shielded(q) || self.cant_be_out(q) { continue }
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
    /// On a copy: everything that deals damage, the most for its mana first. The end, and the way there. `keep`: the mana for Bolt Bend stays.
    fn burn_down(&self, p: u8, keep: bool) -> (Game, Vec<Action>) {
        let mut g = self.probe();
        let keep = keep && g.can_bend(p);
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
                if !h.pl[p as usize].alive || keep && !h.over && !h.can_bend(p) { continue }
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

// ---- what taxes everybody: Manabarbs, Burning Earth, Spellshock
/// Rounds of the damage they do that count when one is cast, and what Spellshock gains in the turn before Ojer Axonil comes (the owner: "on curve the turn
/// before, provided nothing else more important is needed").
const ROUNDS: f32 = 3.0;
const ON_CURVE: f32 = 2.0;

impl Game {
    /// The damage each time, if this is one of the enchantments that hurt whoever taps a land for mana or casts a spell.
    fn taxes(&self, c: CardId) -> Option<i32> {
        let r = &self.def(c).r;
        if self.def(c).types & ENCHANTMENT == 0 { return None }
        if r.barbs.is_some() { return Some(1) }
        r.trig.iter().find(|t| t.on == Ev::Cast && t.f.0.is_empty() && t.cond.is_none()).and_then(|t| match t.fx.first() { Some(Fx::Damage { n: Num::Lit(n), to: Sel::ThatPlayer, .. }) => Some(*n), _ => None })
    }
    /// The life that it takes from q in a round, on p's side of the table: more than half of the lands are tapped, and somewhat more than one spell is cast.
    fn taxed(&self, p: u8, c: CardId, n: i32, q: u8) -> f32 {
        let each = if q == p { n } else { n.max(self.heat(p)) } as f32;
        each * match &self.def(c).r.barbs {
            Some(f) => 0.6 * (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & LAND != 0 && self.fits_at(f, i, p, 0)).count() as f32,
            None => 1.2,
        }
    }
    /// What casting such an enchantment gains beyond its `value`: the life that it takes from the others, less p's own. (On the battlefield it isn't counted:
    /// what his power adds to all engines made the pilot worse.)
    pub(crate) fn lays_on(&self, p: u8, a: Action) -> f32 {
        if self.depth > 0 || self.playout || !self.led_by_heat(p) { return 0.0 }
        let Some(c) = a.cast().and_then(|(f, _)| self.from_card(p, f)) else { return 0.0 };
        let Some(n) = self.taxes(c) else { return 0.0 };
        let w = self.weights(p);
        let lost = |q: u8| { let l = self.pl[q as usize].life; crate::pilot::life_value(l) - crate::pilot::life_value(l - (ROUNDS * self.taxed(p, c, n, q)).round() as i32) };
        let v = self.opps(p).into_iter().map(|q| w[q as usize] * lost(q)).sum::<f32>() - lost(p);
        v.max(0.0) + if self.def(c).r.barbs.is_none() && self.comes(p) == Some(false) { ON_CURVE } else { 0.0 }
    }
    /// The same for those that are on the battlefield in `end` and still in hand here.
    fn laid_on(&self, p: u8, end: &Game) -> f32 {
        let h = &self.pl[p as usize].hand;
        (0..h.len()).filter(|&k| self.taxes(h[k]).is_some() && end.bf.iter().any(|m| m.ctrl == p && m.card == h[k])).map(|k| self.lays_on(p, Action::Cast(From::Hand(k), 0))).sum()
    }
    /// Is Ojer Axonil to come: at once (true), or next turn if there is a land for it (false)? None: he is there, or not to be had so soon.
    fn comes(&self, p: u8) -> Option<bool> {
        if self.heat(p) > 0 { return None }
        if self.calls(p).is_some() { return Some(true) }
        let q = &self.pl[p as usize];
        let cost = match q.hand.iter().find(|&&c| self.def(c).r.amplify) {
            Some(&c) => self.def(c).mv,
            None if q.cmd_zone => self.def(self.deck(p).commander).mv + q.tax,
            None => return None
        };
        let mana: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p).map(|i| self.mana_at(i)).sum();
        (mana + 1 >= cost).then_some(false)
    }
    /// Does it plainly help without him: lands that the others have and p hasn't (Burning Earth)?
    fn helps_already(&self, p: u8, c: CardId) -> bool {
        let opps = self.opps(p);
        let theirs: f32 = opps.iter().map(|&q| self.taxed(p, c, 1, q)).sum();
        self.taxed(p, c, 1, p) < 1.0 && theirs / opps.len().max(1) as f32 >= 2.0
    }
    /// The owner's order: he comes first, and what hurts everybody waits for him, also for the next turn; only Spellshock is for the turn before, and Burning
    /// Earth if it helps already.
    pub(crate) fn after_him(&self, p: u8, r: &mut Vec<(f32, Action)>) {
        if self.playout || !self.led_by_heat(p) || !self.pl[p as usize].hand.iter().any(|&c| self.taxes(c).is_some()) { return }
        let Some(now) = self.comes(p) else { return };
        r.retain(|x| x.1.cast().and_then(|(f, _)| self.from_card(p, f)).is_none_or(|c| self.taxes(c).is_none() || !now && (self.def(c).r.barbs.is_none() || self.helps_already(p, c))));
    }
}

// ---- Bolt Bend and Redirect Lightning
/// A spell or ability with one target that is about to happen, for the spell that changes it.
#[derive(Clone)]
pub struct Bend {
    /// what else it may target
    of: Vec<u32>,
    /// the pilot's choice
    best: u32,
    pub(super) about: CardId,
}
/// Has this effect a target that can be told and changed (alone, or in one of its modes)?
pub(super) fn aims(fx: &Fx) -> bool {
    match fx {
        Fx::Damage { to: Sel::AnyTarget | Sel::Target(_), .. } | Fx::Remove { to: Sel::Target(_), .. } | Fx::Aim { free: false, .. } | Fx::Wane { .. } | Fx::HitPlayer { .. } => true,
        Fx::Choose { of, .. } => of.iter().flatten().any(aims),
        Fx::If { then, other, .. } => then.iter().chain(other).any(aims),
        // --- blocks
        Fx::Watch { fx } | Fx::Track { fx, .. } => fx.iter().any(aims),
        _ => false,
    }
}
pub(crate) fn one_target(fxs: &[Fx]) -> bool {
    // (--- blocks: these have targets of their own, which can't be told here)
    let more = |f: &Fx| matches!(f, Fx::TakeOver { .. } | Fx::Hold { .. } | Fx::Times { .. } | Fx::PayBolt | Fx::TargetPlayers { .. }
        | Fx::Modes { .. } | Fx::Control { to: Sel::Target(_), .. } | Fx::Fix { free: false, .. } | Fx::Portion { free: false, .. } | Fx::Heir { free: false, .. } | Fx::Carry { .. });
    fxs.iter().filter(|f| aims(f)).count() == 1 && !fxs.iter().any(more)
}
/// Is this a spell whose target `other_targets` tells, so that `copy_window` has been open for it?
pub(super) fn seen_before(fxs: &[Fx]) -> bool {
    fxs.iter().filter(|f| matches!(f, Fx::Damage { to: Sel::AnyTarget | Sel::Target(_), .. } | Fx::Remove { to: Sel::Target(_), .. } | Fx::Aim { may: false, free: false, .. })).count() == 1
}
/// What the mana for a Bend is worth to the pilot, in points, if an answer to Ojer Axonil is sure to come before its next turn.
const HOLD: f32 = 3.0;

impl Game {
    /// p's ways to change a target now.
    pub(super) fn bends(&self, p: u8) -> Vec<Action> {
        if !self.led_by_heat(p) && !self.any.staples { return vec![] }
        let h = &self.pl[p as usize].hand;
        (0..h.len()).filter(|&k| self.def(h[k]).types & INSTANT != 0 && matches!(self.def(h[k]).r.spell.first(), Some(Fx::Retarget)))
            .flat_map(|k| [0, 1].map(|x| Action::Cast(From::Hand(k), x)))
            .filter(|&a| (a.cast().is_some_and(|c| c.1 == 0) || a.cast().and_then(|c| self.from_card(p, c.0)).is_some_and(|c| self.def(c).r.other.is_some())) && self.legal(p, a))
            // --- staples (a creature that takes the spell on itself)
            .chain((0..h.len()).filter(|&k| self.any.arms && self.reaims(h[k])).map(|k| Action::Cast(From::Hand(k), 0)).filter(|&a| self.legal(p, a))).collect()
    }
    pub(crate) fn can_bend(&self, p: u8) -> bool { !self.bends(p).is_empty() }
    /// Permanents that a spell or ability of `by`'s with this filter may target.
    pub(crate) fn targets_of(&self, f: &Filter, by: u8, c: &Ctx) -> Vec<u32> {
        (0..self.bf.len()).filter(|&i| self.bf[i].tprot & c.src.colors == 0 && !c.used.contains(&self.bf[i].id) && self.targetable(i, by) && self.fits_at(f, i, by, c.src.id)).map(|i| self.bf[i].id).collect()
    }
    /// The target that this effect's controller chooses, None if it has none (or it can't be told before it happens).
    fn first_target(&mut self, fx: &'static Fx, c: &Ctx) -> Option<u32> {
        let (me, person) = (c.ctrl, self.is_human(c.ctrl));
        let id = |g: &Game, i: usize| g.bf[i].id;
        match fx {
            Fx::Damage { n, to, .. } => { let n = self.num(n, c); if n <= 0 { return None } self.aim_damage(to, n, c.src.kw & DEATHTOUCH != 0, c).map(|t| match t { Target::Player(q) => PLAYER | q as u32, Target::Perm(i) => id(self, i) }) }
            Fx::Remove { how, to } => self.aim_removal(to, *how, c).map(|i| id(self, i)),
            Fx::HitPlayer { .. } | Fx::Aim { .. } | Fx::Wane { .. } if person => None,
            Fx::HitPlayer { .. } => {
                // (the choice is made where it happens: on a copy)
                let mut g = self.probe();
                let life: Vec<i32> = g.pl.iter().map(|q| q.life).collect();
                g.apply(fx, &mut Game::again(c));
                (0..life.len()).find(|&q| g.pl[q].life < life[q]).map(|q| PLAYER | q as u32)
            }
            Fx::Aim { f, own, may, fx, free: false } => {
                let (few, again) = self.aims_again(f, *own, *may, fx, c);
                few.get(self.try_each(me, few.len() + *may as usize, |g, k| if let Some(&x) = few.get(k) { g.aim_trial(x, fx, c, again) })).copied()
            }
            Fx::Wane { n, f, may } if self.wane_to.is_none() => {
                let n = self.num(n, c);
                if n <= 0 { return None }
                let few = self.wane_targets(me, n, f, c);
                few.get(self.try_each(me, few.len() + *may as usize, |g, k| if let Some(i) = few.get(k).and_then(|&x| g.idx(x)) { g.put_minus(i, n, me) })).copied()
            }
            _ => None,
        }
    }
    /// What else it may target.
    fn elsewhere(&self, fx: &Fx, c: &Ctx, at: u32) -> Vec<u32> {
        let p = c.ctrl;
        let players = |own: bool| -> Vec<u32> { (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive && (q == p && own || q != p && self.open_to(q, p))).map(|q| PLAYER | q as u32).collect() };
        let mut v = match fx {
            Fx::Damage { to: Sel::AnyTarget, .. } => {
                let mut v = players(true);
                v.extend((0..self.bf.len()).filter(|&i| self.bf[i].types & (CREATURE | PLANESWALKER) != 0 && self.bf[i].tprot & c.src.colors == 0 && self.targetable(i, p)).map(|i| self.bf[i].id));
                v
            }
            Fx::Damage { to: Sel::Target(f), .. } | Fx::Remove { to: Sel::Target(f), .. } | Fx::Aim { f, .. } | Fx::Wane { f, .. } => self.targets_of(f, p, c),
            Fx::HitPlayer { .. } => players(!self.def(c.src.card).text.contains("target opponent")),
            _ => vec![],
        };
        v.retain(|&x| x != at);
        v
    }
    fn aim_it(&mut self, fx: &Fx, at: Option<u32>) { if let Fx::Wane { .. } = fx { self.wane_to = at } else { self.force = at } }
    /// The one effect of a spell or ability that has a target: who can change that target may do so, then it happens. Did it all end here?
    pub(super) fn run_bent(&mut self, fx: &'static Fx, c: &mut Ctx) -> bool {
        let deep = matches!(fx, Fx::Choose { .. } | Fx::If { .. } | Fx::Watch { .. } | Fx::Track { .. });
        let at = if deep || self.depth > 0 || self.force.is_some() || self.split_second() { None } else { self.bend_window(fx, c) };
        if self.over || self.depth == 0 && !self.pl[c.ctrl as usize].alive { return true }
        if at.is_some() { self.aim_it(fx, at) }
        self.bendable = deep;
        let was = self.src_of.replace((c.src.colors, c.src.types));
        self.apply(fx, c);
        self.src_of = was;
        self.bendable = false;
        if at.is_some() { self.aim_it(fx, None) }
        self.refresh();
        std::mem::take(&mut self.pl[c.ctrl as usize].no_target)
    }
    /// The target, if somebody was asked or has changed it.
    fn bend_window(&mut self, fx: &'static Fx, c: &Ctx) -> Option<u32> {
        let who: Vec<u8> = self.opps(c.ctrl).into_iter().filter(|&q| self.can_bend(q)).collect();
        if who.is_empty() { return None }
        let first = self.first_target(fx, c)?;
        let mut at = first;
        for q in who {
            let (mut acts, mut of) = (self.bends(q), self.elsewhere(fx, c, at));
            // --- staples
            if self.any.arms { self.only_takers(q, fx, c, &mut acts, &mut of) }
            if acts.is_empty() || of.is_empty() || self.over { continue }
            let found = self.best_bend(q, fx, c, at, &of, &acts);
            let a = if self.is_human(q) {
                let to = if at & PLAYER != 0 { let o = (at & !PLAYER) as u8; if o == q { "you".into() } else { self.name(o) } } else { let i = self.idx(at)?; let o = self.bf[i].ctrl; format!("{}{}", if o == q { "your ".into() } else { format!("{}'s ", self.name(o)) }, self.def(self.bf[i].card).name) };
                let title = format!("{}'s {} is aimed at {to}", self.name(c.ctrl), self.def(c.src.card).name);
                let mine = if at & PLAYER != 0 { (at & !PLAYER) as u8 == q } else { self.idx(at).is_some_and(|i| self.bf[i].ctrl == q) };
                self.human_answer(q, &title, Some(c.src.card), mine, |_| acts, |_, _| found.filter(|x| x.0).map_or(Action::Pass, |x| x.1))
            } else { found.filter(|x| x.0).map(|x| x.1) };
            let Some(a) = a else { continue };
            say!(self, "  {} responds to {}:", self.name(q), self.def(c.src.card).name);
            // (what else waits is under it)
            let below = std::mem::take(&mut self.queue);
            let best = found.map_or(of[0], |x| x.2);
            (self.bending, self.bent) = (Some(Bend { of, best, about: c.src.card }), None);
            self.act(q, a);
            self.bending = None;
            self.queue.splice(0..0, below);
            if let Some(t) = self.bent.take() { at = t }
        }
        (at != first || self.is_human(c.ctrl)).then_some(at)
    }
    /// q's best way to change it: is it worth it, the play, the new target.
    fn best_bend(&self, q: u8, fx: &'static Fx, c: &Ctx, at: u32, of: &[u32], acts: &[Action]) -> Option<(bool, Action, u32)> {
        let w = self.weights(q);
        let ends = |mut g: Game, t: u32| {
            if g.over { return g.score(q, &w) }
            g.aim_it(fx, Some(t));
            g.apply(fx, &mut Game::again(c));
            g.aim_it(fx, None);
            g.settle();
            g.score(q, &w)
        };
        // players first, then what is worth the most
        let mut few = of.to_vec();
        let worth = |x: u32| if x & PLAYER != 0 { 99.0 } else { self.idx(x).map_or(0.0, |i| self.perm_value(i)) };
        few.sort_by(|&a, &b| worth(b).total_cmp(&worth(a)));
        few.truncate(10);
        let base = ends(self.probe(), at);
        let best = acts.iter().flat_map(|&a| {
            let mut g = self.probe();
            let next = g.next_id;
            g.act(q, a);
            // --- staples
            if self.any.arms && self.takes_it(q, a) { return vec![(ends(g.probe(), next), a, next)] }
            few.iter().map(|&t| (ends(g.probe(), t), a, t)).collect::<Vec<_>>()
        }).max_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((best.0 > base + 0.05, best.1, best.2))
    }
    /// Bolt Bend resolves.
    pub(super) fn bend_to(&mut self, p: u8, b: Bend) {
        let of: Vec<u32> = b.of.iter().copied().filter(|&x| x & PLAYER != 0 && self.pl[(x & !PLAYER) as usize].alive || self.idx(x).is_some()).collect();
        if of.is_empty() { return }
        let show = |_: &Game, k: usize| if of[k] & PLAYER != 0 { Pick::Player((of[k] & !PLAYER) as u8) } else { Pick::Perm(of[k]) };
        let k = self.ask_by(p, "Which new target?", Some(b.about), of.len(), show, |_| of.iter().position(|&x| x == b.best).unwrap_or(0));
        let Some(&t) = of.get(k) else { return };
        self.bent = Some(t);
        let to = if t & PLAYER != 0 { self.name((t & !PLAYER) as u8) } else { let i = self.idx(t).unwrap(); format!("{} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl)) };
        say!(self, "    {} now targets {to}", self.def(b.about).name);
    }

    // ---- the mana for it
    fn holds_bend(&self, p: u8) -> bool { self.led_by_heat(p) && self.pl[p as usize].hand.iter().any(|&c| matches!(self.def(c).r.spell.first(), Some(Fx::Retarget))) }
    /// What it is worth to p to have the mana for a Bend until its next turn: how likely one of the others is to answer Ojer Axonil by then, as far as the
    /// table shows it (cards in hand, mana, colours, what has already happened to him), and what he costs the next time.
    pub(crate) fn hold_worth(&self, p: u8) -> f32 {
        if self.playout || !self.holds_bend(p) { return 0.0 }
        let Some(m) = self.bf.iter().find(|m| m.ctrl == p && !m.blank && self.def(m.card).r.amplify) else { return 0.0 };
        if m.kw & (HEXPROOF | SHROUD) != 0 { return 0.0 }
        let tax = self.pl[p as usize].tax as f32;
        let miss: f32 = self.opps(p).into_iter().map(|q| {
            let o = &self.pl[q as usize];
            let cards = (o.hand.len() as f32 / 4.0).min(1.0);
            let all: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q).map(|i| self.mana_at(i)).sum();
            let mana = 0.7 * (all as f32 / 4.0).min(1.0) + 0.3 * (self.mana_available(q) as f32 / 2.0).min(1.0);
            // (white and black kill, blue returns and exchanges, red burns, green fights)
            let kind: f32 = [0.5, 0.35, 0.5, 0.3, 0.15].iter().enumerate().filter(|(k, _)| self.deck(q).colors >> k & 1 == 1).map(|x| x.1).sum();
            1.0 - 0.7 * cards * mana * kind.min(0.9)
        }).product();
        (1.0 - miss) * HOLD * (1.0 + 0.25 * tax)
    }
    /// What p loses of that by a play or a line of them (`end`) that spends the mana which would have paid for the Bend.
    fn laid_bare(&self, p: u8, end: &Game) -> f32 { if end.over || self.heat(p) == 0 || !self.can_bend(p) || end.can_bend(p) { 0.0 } else { end.hold_worth(p) } }
    /// Plays that take the mana for a Bend have to be worth it.
    pub(crate) fn hold_back(&self, p: u8, r: &mut [(f32, Action)]) {
        if self.playout || self.heat(p) == 0 || !self.can_bend(p) { return }
        for x in r.iter_mut().filter(|x| x.0 > 0.05 && x.1 != Action::Pass) {
            let mut g = self.probe();
            g.act(p, x.1);
            x.0 -= self.laid_bare(p, &g);
        }
        r.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
}
