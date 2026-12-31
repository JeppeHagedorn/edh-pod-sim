//! What opens cards beyond the most played ones (tools/forge_late.py): keywords made of what is there, and a few rules besides. A child module of game.rs; what has to be
//! looked for goes by `Any::late`, what it remembers is `State` (`Game::late`). Tests: src/tests/late.rs.
use super::*;
use crate::say;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct State {
    /// a permanent spell cast for its sneak cost resolves: whom the attacker that went back to hand had attacked
    pub(super) sneaks: Option<(u8, u32)>,
    /// the creature that the Auras being created now go onto (`Fx::Dress`)
    pub(super) dressing: Option<u32>,
    /// --- named7: how many triggers for a target are waiting for others like that (two Scalelord Reckoners aim at each other)
    nest: u8,
    /// permanents that have become a target this turn (`Rules::first_aim`) / tapped by an effect of a player's, before the triggers look
    pub(super) aimed: Vec<u32>,
    pub(super) tapped: Vec<(u32, u8)>,
    /// where the permanent that is entering comes from, if it wasn't cast
    pub(super) place: Option<Place>,
    /// this spell is exiled as it resolves: it is encoded
    pub(super) encoded: Option<CardId>,
    /// this turn: what dealt damage to which permanent / which creature crewed which Vehicle (`Any::jots`) / a spell was cast for its warp cost
    pub(super) wounds: Vec<(u32, u32)>,
    pub(crate) crews: Vec<(u32, u32)>,
    pub(super) warped: bool,
    /// how many cards each player has cycled this turn
    pub(super) cycled: Vec<u8>,
    /// this combat, once blocks are declared: what blocks each attacker (`Any::jots`)
    pub(super) fights: Vec<(u32, Vec<u32>)>,
    pub(super) declared: bool,
    /// neither (0), day (1) or night (2), and how many spells were cast last turn: by the player whose turn it was, the most by one player
    pub(crate) sky: u8,
    pub(super) casts: (i32, i32),
    /// whose turn it was
    pub(super) last: u8,
}

impl Game {
    /// The other spell on a card has something to do (an Omen: `needs`), and can only be chosen without X where it has none.
    pub(super) fn omen_fits(&self, p: u8, c: CardId, x: i32) -> bool {
        let d = self.def(c);
        (d.cost.x > 0 || x == 1) && d.r.needs.as_ref().is_none_or(|k| self.cond(k, &Ctx { x: if d.cost.x > 0 { x } else { 0 }, ..self.ctx(p, self.card_view(c, p)) }))
    }
    /// ... and it is there: it attacks whom the other one attacked, and nobody blocks it.
    pub(super) fn sneaked(&mut self, id: u32, to: (u8, u32)) {
        if let Some(i) = self.idx(id) { if self.bf[i].attacking.is_some() { self.bf[i].at = to.1; self.unblocked.push(id) } }
    }
    // ---- keywords
    pub(super) fn apply_late(&mut self, fx: &'static Fx, c: &mut Ctx) {
        match fx {
            Fx::Flank => {
                let flanks = |c: CardId, g: &Game| g.def(c).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Flank)));
                let Some(i) = self.idx(c.n as u32).filter(|&i| self.bf[i].blank || !flanks(self.bf[i].card, self)) else { return };
                say!(self, "    flanking: -1/-1 for {}", self.def(self.bf[i].card).name);
                self.bf[i].tp -= 1;
                self.bf[i].tt -= 1;
                self.refresh();
            }
            Fx::Renown { n } => {
                let Some(i) = self.idx(c.src.id).filter(|&i| self.bf[i].worn_out >> 62 & 1 == 0) else { return };
                say!(self, "    {} becomes renowned", self.def(self.bf[i].card).name);
                self.bf[i].worn_out |= 1 << 62;
                self.add_counters(i, *n);
                self.refresh();
            }
            Fx::Encode { name } => {
                // (a copy is nowhere: it can't be encoded)
                let mine = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == c.ctrl && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                if self.copying || mine(self).is_empty() { return }
                let best = |g: &Game| mine(g).into_iter().max_by_key(|&i| { let m = &g.bf[i]; (g.side(i) == c.ctrl, m.kw & (UNBLOCKABLE | FLYING | SHADOW | MENACE) != 0, m.p > 0, m.p + m.t) });
                let Some(i) = self.choose_perm(c.ctrl, "Encode it on which creature?", Some(c.src.card), true, mine, best) else { return };
                let k = self.db.index[name];
                say!(self, "    encoded on {}", self.def(self.bf[i].card).name);
                self.bf[i].given.get_or_insert_default().push((k, true));
                self.late.encoded = Some(c.src.card);
            }
            // (the mark of what is monstrous: no Case ever is)
            Fx::Solve => if let Some(i) = self.idx(c.src.id).filter(|&i| self.bf[i].worn_out >> 63 == 0) {
                say!(self, "    {} is solved", self.def(self.bf[i].card).name);
                self.bf[i].worn_out |= 1 << 63;
                self.refresh();
            }
            Fx::BackAs { name, mine } => {
                // (not a token, nor a copy of such a card)
                let turns = |k: CardId| crate::db::effects(&self.def(k).r).into_iter().flatten().any(|f| matches!(f, Fx::BackAs { name: n, .. } if n == name));
                let (real, owner) = (c.src.real, c.src.owner);
                if real == NO_CARD || !turns(real) { return }
                let Some(k) = self.pl[owner as usize].gy.iter().rposition(|&x| x == real) else { return };
                self.pl[owner as usize].gy.remove(k);
                say!(self, "    {} returns as {name}", self.def(real).name);
                (self.place, self.back_of) = (Some(Place::Graveyard), Some(real));
                let id = self.enter(self.db.index[name], owner, if *mine { c.ctrl } else { owner }, 0, false, false, None);
                if let Some(i) = self.idx(id) { c.it = self.view(i) }
            }
            Fx::Sky { to } => self.turn_sky(match to.as_str() { "day" => 1, "night" => 2, _ => if self.late.sky == 1 { 2 } else { 1 } }),
            Fx::Mounted { to } => for id in self.aim_perms(None, "Which # is saddled?", to, c) { if let Some(i) = self.idx(id).filter(|&i| self.def(self.bf[i].card).r.saddle) { self.bf[i].crewed = true } },
            Fx::LetPlay { until, free, any, f, one, cond, tied } => {
                let me = c.ctrl;
                let last = match until {
                    Span2::Turn => self.turn,
                    Span2::Ever => u32::MAX,
                    // (the end of p's next turn: the living players from here to there)
                    Span2::NextTurn => { let n = self.pl.len() as u8; self.turn + if self.active == me { self.alive().len() as u32 } else { (1..n).map(|k| (self.active + k) % n).take_while(|&q| q != me).filter(|&q| self.pl[q as usize].alive).count() as u32 + 1 } }
                };
                // (first all out, then all in: cards of one name are alike)
                let mut terms = vec![];
                // --- named7
                let by = cond.as_ref().map_or(0, |k| self.lease(c.src, *tied, k));
                let mut of = self.moved.clone();
                if *one {
                    of.retain(|v| v.real != NO_CARD && self.fits(f, &self.plain_view(v.real, v.owner), me, c.src.id));
                    let ks: Vec<CardId> = of.iter().map(|v| v.real).collect();
                    let best = |g: &Game| (0..ks.len()).max_by(|&a, &b| { let v = |k: CardId| { let d = g.def(k); (if d.types & LAND != 0 { 1.5 } else { d.mv as f32 }) - if d.mv > g.bf.iter().filter(|m| m.ctrl == me && m.types & LAND != 0).count() as i32 + 1 { 4.0 } else { 0.0 } }; v(ks[a]).total_cmp(&v(ks[b])) });
                    let Some(k) = self.choose_card(me, "Which of them may you play?", Some(c.src.card), false, &ks, best) else { return };
                    of = vec![of[k]];
                }
                for v in of {
                    let (card, o) = (v.real, v.owner);
                    if card == NO_CARD || !self.fits(f, &self.plain_view(card, o), me, c.src.id) { continue }
                    // (it lies in exile, or is playable already: on other terms from now on)
                    if let Some(k) = self.pl[o as usize].gone.iter().rposition(|&x| x == card) { self.pl[o as usize].gone.remove(k); }
                    else if let Some(k) = self.pl[me as usize].exile.iter().rposition(|x| x.card == card && x.owner == o) { self.pl[me as usize].exile.remove(k); }
                    else { continue }
                    say!(self, "    {} may play {} from exile", self.name(me), self.def(card).name);
                    terms.push(Playable { card, until: last, burn: 0, free: *free, owner: o, any: *any, by });
                }
                self.pl[me as usize].exile.extend(terms);
            }
            Fx::CastCipher { name } => {
                self.prepaid = true;
                self.cast_free(c.ctrl, self.db.index[name], c.ctrl, After::Nowhere, false, false);
                self.prepaid = false;
            }
            _ => {}
        }
    }
    /// What others give permanent m protection from.
    pub(super) fn lent_prot<'a>(&'a self, m: &'a Perm) -> impl Iterator<Item = &'static Filter> + 'a {
        self.bf.iter().filter(|a| !a.blank && !self.def(a.card).r.prot_lend.is_empty()).flat_map(move |a| self.def(a.card).r.prot_lend.iter()
            .filter(move |(f, _)| self.idx(m.id).is_some_and(|i| self.fits_at(f, i, a.ctrl, a.id))).map(|(_, q)| q))
    }
    /// Does a source of these colours and types, about which no more is known, fit what permanent i is protected from?
    pub(crate) fn kind_of_source(&self, i: usize, f: &Filter, colors: u8, types: u8) -> bool {
        // (what asks for more, a creature type or a size, isn't told by these; a filter may look the card up, so it is a plain one)
        let v = View { id: 0, card: self.db.treasure, colors: colors & 31, types, subs: 0, kw: 0, mv: 1000, counters: 0, charge: 0, token: false, legendary: false, commander: false, ..self.view(i) };
        types != 0 && self.fits(f, &v, self.bf[i].ctrl, self.bf[i].id)
    }
    /// Hexproof from sources of these colours or types.
    pub(crate) fn hidden_from(&self, i: usize, colors: u8, types: u8) -> bool {
        // --- named7 (Tam)
        if self.any.named && colors & 31 & self.view(i).colors != 0 && self.bf[i].types & CREATURE != 0 && self.bf.iter().any(|m| m.ctrl == self.bf[i].ctrl && m.id != self.bf[i].id && !m.blank && self.def(m.card).r.veils) { return true }
        !self.bf[i].blank && self.def(self.bf[i].card).r.hex_from.as_ref().is_some_and(|(k, t)| {
            k.chars().any(|c| "WUBRG".find(c).is_some_and(|j| colors >> j & 1 == 1)) || t.split_whitespace().any(|w| crate::db::type_bit(w).is_some_and(|b| types & b != 0))
        })
    }

    // ---- events
    /// Something has happened with the permanent at i.
    pub(super) fn tell_it(&mut self, ev: Ev, i: usize, that: u8, n: i32) {
        if self.any.tells { let v = self.view(i); self.emit_n(ev, v, that, n) }
    }
    /// ... with a player.
    pub(super) fn tell_of(&mut self, ev: Ev, p: u8, n: i32) {
        if self.any.tells {
            let v = self.plain_view(self.deck(p).commander, p);
            self.emit_n(ev, v, p, n);
            // (for cards that say "scry or surveil")
            if matches!(ev, Ev::Scried | Ev::Surveiled) { self.emit_n(Ev::Foreseen, v, p, n) }
        }
    }
    /// The permanent at i has become the target of a spell or an ability of `by`'s (`n` as in `Ev::Touched`). What triggers resolves before that does anything. Where the permanent is
    /// now; None: it is gone, or the first aim at it this turn comes to nothing.
    pub(super) fn touched(&mut self, i: usize, by: u8, n: i32) -> Option<usize> {
        let id = self.bf[i].id;
        let v = self.view(i);
        // (each of them has to pick a new target: six deep is as far as this goes)
        if self.any.tells && self.late.nest < 6 {
            self.late.nest += 1;
            let before = std::mem::take(&mut self.queue);
            self.emit_n(Ev::Touched, v, by, n);
            if !self.queue.is_empty() {
                let (spell, colors, src) = (self.by_spell, self.by_colors, self.src_of);
                self.settle();
                (self.by_spell, self.by_colors, self.src_of) = (spell, colors, src);
            }
            let after = std::mem::replace(&mut self.queue, before);
            self.queue.extend(after);
            self.late.nest -= 1;
        }
        if self.any.late {
            let keeps = |g: &Game| g.bf.iter().any(|m| !m.blank && g.def(m.card).r.first_aim.as_ref().is_some_and(|f| g.fits(f, &v, m.ctrl, m.id)));
            if self.late.aimed.contains(&id) { return self.idx(id) }
            self.late.aimed.push(id);
            if keeps(self) { say!(self, "    countered: the first one this turn that aims at {}", self.def(v.card).name); return None }
        }
        self.idx(id)
    }
    /// p has cycled this card ("amount": how many this turn, with it).
    pub(super) fn cycled(&mut self, p: u8, card: CardId) {
        let v = self.card_view(card, p);
        self.late.cycled.push(p);
        let n = self.late.cycled.iter().filter(|&&q| q == p).count() as i32;
        self.emit_n(Ev::Cycled, v, p, n)
    }
    /// It has become tapped: by whom, where an effect did it.
    pub(super) fn tapped_by(&mut self, v: View) {
        if let Some(k) = self.late.tapped.iter().position(|x| x.0 == v.id) { let (_, q) = self.late.tapped.remove(k); self.emit(Ev::TapBy, v, q) }
    }
    pub(super) fn late_cond(&self, k: &Cond) -> bool {
        match k { Cond::QuietTurn => self.late.casts.1 == 0, Cond::BusyTurn => self.late.casts.1 >= 2, _ => self.late.sky == 2 }
    }
    /// It becomes day (1) or night (2): what is bound to it turns over.
    pub(super) fn turn_sky(&mut self, to: u8) {
        let was = std::mem::replace(&mut self.late.sky, to);
        if was == to { return }
        say!(self, "  it becomes {}", if to == 2 { "night" } else { "day" });
        for id in self.bf.iter().map(|m| m.id).collect::<Vec<_>>() {
            let Some(i) = self.idx(id) else { continue };
            let Some((name, night)) = &self.def(self.bf[i].card).r.bound else { continue };
            if *night == (to == 2) || self.bf[i].blank { continue }
            let new = self.db.index[name];
            self.turn_into(i, new);
            self.refresh();
            if let Some(i) = self.idx(id) { let p = self.bf[i].ctrl; self.tell_it(Ev::Transformed, i, p, 0) }
        }
        self.refresh();
        if was != 0 { self.tell_of(Ev::Sky, self.active, 0) }
    }
    /// It enters: there is day or night from now on, and at night it has its other face up.
    pub(super) fn under_the_sky(&mut self, id: u32) {
        if self.late.sky == 0 { self.turn_sky(1) }
        let Some(i) = self.idx(id) else { return };
        if let (2, Some((name, false))) = (self.late.sky, &self.def(self.bf[i].card).r.bound) { let new = self.db.index[name]; self.turn_into(i, new); self.refresh() }
    }
    /// The untap step: by what the last turn's player cast.
    pub(super) fn dusk_or_dawn(&mut self) {
        if self.late.sky == 1 && self.late.casts.0 == 0 { self.turn_sky(2) } else if self.late.sky == 2 && self.late.casts.0 >= 2 { self.turn_sky(1) }
    }
    /// A new turn.
    pub(super) fn late_turn(&mut self) {
        let last = self.late.last;
        self.late.casts = (self.pl[last as usize].cast_all, self.pl.iter().map(|q| q.cast_all).max().unwrap_or(0));
        self.late.last = self.active;
        if self.late.sky != 0 { self.dusk_or_dawn() } self.late.aimed.clear(); self.late.tapped.clear(); self.late.wounds.clear(); self.late.crews.clear(); self.late.warped = false; self.late.cycled.clear() }
    // ---- numbers and filters
    pub(super) fn num_late(&self, n: &Num, c: &Ctx) -> i32 {
        match n {
            // (once it has left nobody knows any more what it had exiled)
            Num::Kept(f) => self.idx(c.src.id).map_or(0, |i| self.bf[i].kept.iter().filter(|&&(k, o)| self.fits(f, &self.plain_view(k, o), c.ctrl, 0)).count() as i32),
            Num::Warps => self.late.warped as i32,
            Num::ExiledOpp(f) => self.alive().into_iter().filter(|&q| q != c.ctrl).map(|q| {
                let l = &self.pl[q as usize];
                let own = l.gone.iter().chain(l.exile.iter().map(|e| &e.card)).chain(l.suspended.iter().map(|s| &s.0));
                own.filter(|&&k| self.fits(f, &self.plain_view(k, q), c.ctrl, 0)).count() as i32
            }).sum(),
            _ => unreachable!(),
        }
    }
    /// What `less_first` takes off this spell of p's.
    pub(super) fn less_for_first(&self, p: u8, v: &View) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).flat_map(|m| self.def(m.card).r.less_first.iter().map(move |l| (m, l)))
            .filter(|(m, l)| self.fits(&l.f, v, p, m.id) && !self.past.iter().any(|(e, x)| *e == Ev::Cast && x.ctrl == p && self.fits(&l.f, x, p, m.id)))
            .map(|(m, l)| self.num(&l.n, &Ctx { src: View { id: m.id, ..*v }, ..self.ctx(p, *v) })).sum()
    }
    /// What spells of p's cost less, or more, for being aimed at permanent i.
    pub(super) fn late_aim(&self, p: u8, card: CardId, i: usize) -> i32 {
        let c = |src: View| Ctx { it: self.view(i), ..self.ctx(p, src) };
        let v = self.card_view(card, p);
        let own: i32 = self.def(card).r.aim_less.iter().filter(|a| a.of.is_none() && self.fits_at(&a.f, i, p, 0)).map(|a| self.num(&a.n, &c(v))).sum();
        own + self.bf.iter().enumerate().filter(|(_, m)| m.ctrl == p && !m.blank).flat_map(|(k, m)| self.def(m.card).r.aim_less.iter().map(move |a| (k, m, a)))
            .filter(|(_, m, a)| a.of.as_ref().is_some_and(|f| self.fits(f, &v, p, m.id)) && self.fits_at(&a.f, i, p, m.id)).map(|(k, _, a)| self.num(&a.n, &c(self.view(k)))).sum::<i32>()
    }
    /// The price of cycling this card of p's.
    pub(crate) fn cycle_cost(&self, p: u8, card: CardId, k: Cost) -> Cost {
        // --- names4 (abilities of cards in hand, too: Zirda)
        let mut k = if self.thrifty(p) { self.thrift(&self.card_view(card, p), k, false) } else { k };
        if !self.any.late { return k }
        let v = self.card_view(card, p);
        for (m, t) in self.bf.iter().filter(|m| !m.blank).filter_map(|m| self.def(m.card).r.thrift.as_ref().filter(|t| t.cycles.is_some()).map(|t| (m, t))) {
            let n = self.num(&t.n, &self.ctx(m.ctrl, v));
            // (what makes it dearer does so for everybody)
            if n > 0 && m.ctrl != p { continue }
            let least = (!t.all && k.g > 0 && k.mv() == k.g as i32) as i32;
            k.g = (k.g as i32 - n).max(least).max(0) as u8;
        }
        k
    }
    /// "Damage can't be prevented."
    pub(super) fn sure_hits(&self) -> bool {
        self.bf.iter().any(|m| !m.blank && self.def(m.card).r.sure_hits) || self.any.lasting && self.rulings().iter().any(|r| self.def(r.1).r.sure_hits)
    }
    /// How much of what everybody can see of the others (or of p's own deck) has this colour.
    pub(super) fn hue_worth(&self, p: u8, c: usize, foe: bool) -> f32 {
        let has = |k: u8| (k >> c & 1) as f32;
        if !foe { return self.deck(p).cards.iter().map(|&k| self.def(k)).filter(|d| d.types & LAND == 0).map(|d| has(d.colors)).sum::<f32>() + 1000.0 * has(self.deck(p).colors) }
        self.opps(p).into_iter().map(|q| 3.0 * has(self.deck(q).colors)).sum::<f32>() + self.bf.iter().filter(|m| m.ctrl != p).map(|m| has(self.def(m.card).colors)).sum::<f32>()
    }
    fn akin_to(&self, a: &View, b: &View) -> bool {
        let (d, e) = (self.def(a.card), self.def(b.card));
        // (a kindred card has creature types, too, as far as the loaded cards ask for them)
        let kin = |v: &View, d: &Card| (d.types | v.types) & CREATURE != 0 || !d.kinds.is_empty() || v.subs & !self.db.other_types != 0;
        if !kin(a, d) || !kin(b, e) { return false }
        let any = |v: &View, d: &Card| v.kw & CHANGELING != 0 || d.kw & CHANGELING != 0;
        let has = |v: &View, d: &Card| v.subs & !self.db.other_types != 0 || !d.kinds.is_empty();
        a.subs & b.subs & !self.db.other_types != 0 && !any(a, d) && !any(b, e) || d.kinds.iter().any(|t| e.kinds.contains(t)) || any(a, d) && (any(b, e) || has(b, e)) || any(b, e) && has(a, d)
    }
    /// One word of a filter (`Late`).
    pub(super) fn fits_late(&self, w: &crate::db::Late, v: &View, me: u8, me_id: u32) -> bool {
        use crate::db::Late as L;
        let at = |id: u32| self.idx(id).map(|i| &self.bf[i]);
        let fights = |a: u32, b: u32| self.late.fights.iter().any(|x| x.0 == a && x.1.contains(&b));
        let aura = |not: Option<u32>, of: Option<u8>| v.id != 0 && self.bf.iter().any(|a| a.attached == v.id && Some(a.id) != not && of.is_none_or(|q| q == a.ctrl) && (self.hot(a.card).aura || self.def(a.card).r.equip.as_ref().is_some_and(|q| q.bestow)));
        match w {
            L::Recent => self.past.iter().any(|(e, x)| matches!(e, Ev::Die | Ev::Grave) && !x.token && x.owner == v.owner && (x.card == v.card || x.real == v.card)),
            L::Unblocked => self.late.declared && at(v.id).is_some_and(|m| m.attacking.is_some() && !m.blocked),
            // (what has left: as it was)
            L::Unattacking => at(v.id).map_or(!v.attacking, |m| m.attacking.is_none()),
            L::Unblocking => at(v.id).map_or(!self.late.fights.iter().any(|x| x.1.contains(&v.id)), |m| !m.blocking),
            L::NonSnow => !self.def(v.card).snow,
            L::Renowned => at(v.id).is_some_and(|m| m.worn_out >> 62 & 1 == 1),
            L::Monstrous => at(v.id).is_some_and(|m| m.worn_out >> 63 == 1),
            L::Mightiest => v.types & CREATURE != 0 && self.bf.iter().all(|m| m.types & CREATURE == 0 || m.p <= v.p),
            L::KinIt => self.now.is_some_and(|n| self.akin_to(v, &at(n.2.id).map_or(n.2, |m| self.view(self.idx(m.id).unwrap())))),
            L::KinSrc => at(me_id).is_some_and(|m| self.akin_to(v, &self.view(self.idx(m.id).unwrap()))),
            L::Flashback => { let r = &self.def(v.card).r; r.flashback.is_some() || r.flashback_tap.is_some() }
            // (the other side of a modal double-faced card is no Adventure)
            L::Adventure => { let d = self.def(v.card); !d.r.half_mode && d.half.is_some_and(|h| self.def(h).types & PERMANENT == 0) }
            L::BasicType => ["Plains", "Island", "Swamp", "Mountain", "Forest"].iter().any(|t| self.def(v.card).kind_of(t)),
            L::WoundedBySrc => self.late.wounds.contains(&(me_id, v.id)),
            L::WoundedByBearer => at(me_id).is_some_and(|m| m.attached != 0 && self.late.wounds.contains(&(m.attached, v.id))),
            L::BlocksSrc => fights(me_id, v.id),
            L::BlockedBySrc => fights(v.id, me_id),
            L::BlocksIt => self.now.is_some_and(|n| fights(n.2.id, v.id)),
            L::Sum(n) => v.p + v.t <= *n,
            L::AuraYours => aura(None, Some(me)),
            L::AuraOther => aura(Some(me_id), None),
            L::OfMarked => at(me_id).is_some_and(|m| m.mark == Some(v.ctrl)),
            L::OwnMarked => at(me_id).is_some_and(|m| m.mark == Some(v.owner)),
            L::AtMarked => at(me_id).is_some_and(|m| m.mark.is_some() && at(v.id).is_some_and(|a| a.attacking == m.mark && a.at == 0)),
            L::Unworn => at(me_id).is_none_or(|m| m.attached != v.id),
            L::AtPlayer => at(v.id).is_some_and(|m| m.attacking.is_some() && m.at == 0),
            L::Saddled => at(v.id).is_some_and(|m| m.crewed),
            L::CrewedSrc => self.late.crews.contains(&(me_id, v.id)),
        }
    }
}

#[cfg(test)]
impl Game {
    pub fn sky(&self) -> u8 { self.late.sky }
    pub fn warp_now(&mut self) { self.late.warped = true }
    pub fn late_crew(&mut self, v: u32, by: u32) { self.late.crews.push((v, by)) }
    /// An effect of a card of p's, by itself.
    pub fn does_for(&mut self, p: u8, fx: &'static Fx) { let mut c = self.ctx(p, self.plain_view(self.deck(p).commander, p)); self.apply(fx, &mut c); self.settle() }
    /// ... of permanent `id`, with this number.
    pub fn does_with(&mut self, fx: &'static Fx, id: u32, n: i32) { let v = self.view(self.idx(id).unwrap()); let mut c = Ctx { n, ..self.ctx(v.ctrl, v) }; self.apply(fx, &mut c); self.settle() }
}
/// Takes these symbols off a cost; what is left of them is generic mana (118.7c), and so are digits.
pub(super) fn hues_off(cost: &mut Cost, hues: &str) -> i32 {
    let mut g = 0;
    for h in hues.chars() {
        if let Some(d) = h.to_digit(10) { g += d as i32; continue }
        let Some(k) = COLORS.iter().position(|&c| c == h) else { continue };
        if cost.c[k] > 0 { cost.c[k] -= 1 } else if cost.h.1 > 0 && cost.h.0 >> k & 1 == 1 { cost.h.1 -= 1; if cost.h.1 == 0 { cost.h.0 = 0 } } else { g += 1 }
    }
    g
}
