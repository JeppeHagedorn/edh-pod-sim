//! What opens cards beyond the most played ones (tools/forge_late.py): keywords made of what is there, and a few rules besides. A child module of game.rs; what has to be
//! looked for goes by `Any::late`, what it remembers is `State` (`Game::late`). Tests: src/tests/late.rs.
use super::*;
use crate::say;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct State {
    /// a permanent spell cast for its sneak cost resolves: whom the attacker that went back to hand had attacked
    pub(super) sneaks: Option<(u8, u32)>,
    /// permanents that have become a target this turn (`Rules::first_aim`) / tapped by an effect of a player's, before the triggers look
    pub(super) aimed: Vec<u32>,
    pub(super) tapped: Vec<(u32, u8)>,
    /// where the permanent that is entering comes from, if it wasn't cast
    pub(super) place: Option<Place>,
    /// this spell is exiled as it resolves: it is encoded
    pub(super) encoded: Option<CardId>,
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
    pub(super) fn apply_late(&mut self, fx: &Fx, c: &mut Ctx) {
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
    pub(super) fn kind_of_source(&self, i: usize, f: &Filter, colors: u8, types: u8) -> bool {
        // (what asks for more, a creature type or a size, isn't told by these)
        let v = View { id: 0, card: NO_CARD, colors: colors & 31, types, subs: 0, kw: 0, mv: 1000, counters: 0, charge: 0, token: false, legendary: false, commander: false, ..self.view(i) };
        types != 0 && self.fits(f, &v, self.bf[i].ctrl, self.bf[i].id)
    }
    /// Hexproof from sources of these colours or types.
    pub(crate) fn hidden_from(&self, i: usize, colors: u8, types: u8) -> bool {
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
        if self.any.tells { let v = self.plain_view(self.deck(p).commander, p); self.emit_n(ev, v, p, n) }
    }
    /// The permanent at i has become the target of a spell or an ability of `by`'s (`n` as in `Ev::Touched`). What triggers resolves before that does anything. Where the permanent is
    /// now; None: it is gone, or the first aim at it this turn comes to nothing.
    pub(super) fn touched(&mut self, i: usize, by: u8, n: i32) -> Option<usize> {
        let id = self.bf[i].id;
        let v = self.view(i);
        if self.any.tells {
            let before = std::mem::take(&mut self.queue);
            self.emit_n(Ev::Touched, v, by, n);
            if !self.queue.is_empty() {
                let (spell, colors, src) = (self.by_spell, self.by_colors, self.src_of);
                self.settle();
                (self.by_spell, self.by_colors, self.src_of) = (spell, colors, src);
            }
            let after = std::mem::replace(&mut self.queue, before);
            self.queue.extend(after);
        }
        if self.any.late {
            let keeps = |g: &Game| g.bf.iter().any(|m| !m.blank && g.def(m.card).r.first_aim.as_ref().is_some_and(|f| g.fits(f, &v, m.ctrl, m.id)));
            if self.late.aimed.contains(&id) { return self.idx(id) }
            self.late.aimed.push(id);
            if keeps(self) { say!(self, "    countered: the first one this turn that aims at {}", self.def(v.card).name); return None }
        }
        self.idx(id)
    }
    /// p has cycled this card.
    pub(super) fn cycled(&mut self, p: u8, card: CardId) {
        let v = self.card_view(card, p);
        self.emit_n(Ev::Cycled, v, p, 0)
    }
    /// It has become tapped: by whom, where an effect did it.
    pub(super) fn tapped_by(&mut self, v: View) {
        if let Some(k) = self.late.tapped.iter().position(|x| x.0 == v.id) { let (_, q) = self.late.tapped.remove(k); self.emit(Ev::TapBy, v, q) }
    }
    /// A new turn.
    pub(super) fn late_turn(&mut self) { self.late.aimed.clear(); self.late.tapped.clear() }
}

#[cfg(test)]
impl Game {
    /// An effect of a card of p's, by itself.
    pub fn does_for(&mut self, p: u8, fx: &'static Fx) { let mut c = self.ctx(p, self.plain_view(self.deck(p).commander, p)); self.apply(fx, &mut c); self.settle() }
    /// ... of permanent `id`, with this number.
    pub fn does_with(&mut self, fx: &'static Fx, id: u32, n: i32) { let v = self.view(self.idx(id).unwrap()); let mut c = Ctx { n, ..self.ctx(v.ctrl, v) }; self.apply(fx, &mut c); self.settle() }
}
