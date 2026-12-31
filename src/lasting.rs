//! Rules with a duration that belong to no permanent (`Fx::Rule`: "whenever a creature dies this turn", "prevent all damage ... this turn", emblems), and triggers that
//! permanents have for a while (`Fx::Grant`). Each is an entry of its own among the tokens. Statics in layers, changed shapes and copies would belong here, too (step 6 of
//! the plan in CLAUDE.md). A child module of game.rs; what has to be looked for goes by `Any::lasting`: old tables never get here. Tests: src/tests/lasting.rs;
//! converter: the class in tools/forge_lasting.py.
use super::*;
use crate::say;

/// A rule that is there for a while: its entry, the permanent that made it (0: none), when it ends, the turn it was made in.
#[derive(Clone)]
pub struct Rule {
    pub(crate) card: CardId,
    /// (--- names3) whose next turn ends it, if that isn't the one who has it
    pub(crate) whose: Option<u8>,
    pub(super) id: u32,
    pub(super) until: Till,
    pub(super) made: u32,
}

impl Perm {
    /// The triggers that it has been given: their entries, and whether they stay.
    pub(crate) fn gifts(&self) -> &[(CardId, bool)] { self.given.as_ref().map_or(&[], |v| &v[..]) }
}

impl Game {
    /// Every emblem and every rule: whose, its entry, the permanent it came from (0: none, a spell), is it an emblem?
    pub(super) fn rulings(&self) -> Vec<(u8, CardId, u32, bool)> {
        let mut out = vec![];
        for (q, p) in self.pl.iter().enumerate().filter(|x| x.1.alive) {
            out.extend(p.emblems.iter().map(|&k| (q as u8, k, 0, true)));
            out.extend(p.rules.iter().map(|r| (q as u8, r.card, r.id, false)));
        }
        out
    }
    /// The entries of q's emblems and rules.
    pub(super) fn rulings_for(&self, q: u8) -> Vec<CardId> { if self.any.lasting || self.any.named { self.pl[q as usize].emblems.iter().copied().chain(self.pl[q as usize].rules.iter().map(|r| r.card)).collect() } else { vec![] } }
    /// Who asks for a rule of q's: the permanent that made it ("each other creature"), or the rule itself.
    pub(super) fn ruling_ctx(&self, q: u8, card: CardId, id: u32) -> Ctx {
        let v = match self.idx(id) { Some(i) if id != 0 => View { card, ..self.view(i) }, _ => View { id, ..self.plain_view(card, q) } };
        self.ctx(q, v)
    }
    pub(super) fn apply_lasting(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Rule { name, until } => self.pl[me as usize].rules.push(Rule { card: self.db.index[name], id: c.src.id, until: *until, made: self.turn, whose: None }),
            Fx::Grant { name, to, ever } => {
                let card = self.db.index[name];
                for id in self.sel_perms(None, to, c) {
                    let Some(i) = self.idx(id) else { continue };
                    self.bf[i].given.get_or_insert_default().push((card, *ever));
                    say!(self, "    {} has another ability", self.def(self.bf[i].card).name);
                }
            }
            Fx::CopyAs { of, n, types, sub, pt, colors, kw, tapped, common, haste, until, may, noble, sole } => {
                let n = self.num(n, c);
                let bits = types.split_whitespace().filter_map(type_bit).fold(0, |a, b| a | b);
                let shape = blocks::Shape { types: bits, subs: sub.split_whitespace().fold(0, |a, w| a | self.db.sub_bit(w)), kw: kw.0, pt: *pt, colors: (!colors.is_empty()).then(|| mask_of(colors) & 31), lasting: true, copied: true, noble: *noble, sole: *sole, ..Default::default() };
                // --- named (the size of a token and what a copy is besides are copied, too)
                type Model = (CardId, bool, Option<[i32; 2]>, Vec<blocks::Shape>);
                let go = |g: &mut Game, (card, plain, size, was): Model| g.as_one(|g| for _ in 0..n {
                    if g.swarms(me, card) { break }
                    // (its own colours stay: "in addition to its other colors")
                    let shape = blocks::Shape { colors: shape.colors.map(|k| if *sole { k } else { k | g.def(card).colors }), ..shape.clone() };
                    (g.garb, g.token_copy) = (Some(Box::new(events::Garb { shapes: was.iter().cloned().chain([shape]).collect(), common: *common || plain, ..Default::default() })), Some(*until));
                    if pt.is_none() { g.token_pt = size }
                    g.enter(card, me, me, 0, *tapped, *haste, None);
                });
                let what = |g: &Game, id: u32| -> Option<Model> { g.idx(id).map(|i| { let m = &g.bf[i]; (m.card, m.common, m.imprint.map(|x| x.0), m.shapes.iter().filter(|s| s.copied).cloned().collect()) }) };
                let of: Vec<Model> = match of {
                    Sel::Target(f) => {
                        let mut all: Vec<(f32, CardId, u32)> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, c.src.id) && self.targetable(i, me)).map(|i| (-self.perm_value(i), self.bf[i].card, self.bf[i].id)).collect();
                        all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
                        if !self.is_human(me) { let mut seen = vec![]; all.retain(|x| !seen.contains(&x.1) && { seen.push(x.1); true }); all.truncate(6) }
                        if all.is_empty() { self.pl[me as usize].no_target = true; return }
                        let m = all.len() + *may as usize;
                        let k = self.ask_by(me, "Copy which #?", Some(c.src.card), m, |_, k| all.get(k).map_or(Pick::Text("None".into()), |x| Pick::Perm(x.2)), |g| g.try_fight(me, m, |g, k| if let Some(x) = all.get(k) { if let Some(m) = what(g, x.2) { go(g, m) } }));
                        all.get(k).and_then(|x| what(self, x.2)).into_iter().collect()
                    }
                    // (what has died is copied as it was)
                    Sel::It if self.idx(c.it.id).is_none() => if c.it.id == blocks::NOTHING { vec![] } else { vec![(c.it.card, false, None, vec![])] },
                    Sel::Src if self.idx(c.src.id).is_none() => vec![(c.src.card, false, None, vec![])],
                    s => self.sel_perms(None, s, c).into_iter().filter_map(|id| what(self, id)).collect(),
                };
                for m in of { go(self, m) }
            }
            Fx::Prepare { to } => for id in self.sel_perms(None, to, c) {
                let Some(i) = self.idx(id) else { continue };
                if !self.bf[i].ready { say!(self, "    {} is prepared", self.def(self.bf[i].card).name) }
                self.bf[i].ready = true;
            },
            Fx::CastCopy { name } => {
                let Some(i) = self.idx(c.src.id).filter(|&i| self.bf[i].ready) else { return };
                self.bf[i].ready = false;
                self.prepaid = true;
                self.cast_free(me, self.db.index[name], me, After::Nowhere, false, false);
                self.prepaid = false;
            }
            Fx::FlashOne { f } => {
                let mut all: Vec<CardId> = self.pl[me as usize].gy.iter().copied().filter(|&k| { let q = &self.pl[me as usize]; q.flashy.iter().filter(|&&x| x == k).count() < q.gy.iter().filter(|&&x| x == k).count() } && self.fits(f, &self.card_view(k, me), me, c.src.id)).collect();
                all.sort_by_key(|&k| (-self.def(k).mv, k));
                all.dedup();
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                // (the dearest one that can be paid for)
                let k = self.ask_by(me, "Which card gains flashback?", Some(c.src.card), all.len(), |_, k| Pick::Card(all[k]), |g| all.iter().position(|&k| g.time_for(me, k, false) && g.can_pay(me, &g.def(k).cost, Some(&g.card_view(k, me)), 0)).unwrap_or(0));
                say!(self, "    {} gains flashback", self.def(all[k]).name);
                self.pl[me as usize].flashy.push(all[k]);
            }
            Fx::LifeIs { n, who } => {
                let n = self.num(n, c);
                for q in self.players(who, c) {
                    let d = n - self.pl[q as usize].life;
                    say!(self, "    {} has {n} life", self.name(q));
                    if d > 0 { self.gain(q, d) } else { self.lose_life(q, -d) }
                }
            }
            _ => {}
        }
    }
    /// The rules that last: after everything else in `refresh`, in the order of layers and then of time (behind `Any::lasting`).
    pub(super) fn refresh_lasting(&mut self) {}
}
