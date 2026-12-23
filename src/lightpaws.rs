//! Rules that came with the Light-Paws deck: Auras that do more than P/T and keywords (protection that throws off other
//! Auras, umbra armor, damage taken for the player), the search for the next Aura, and restrictions for everybody (`Laws`).
use super::*;
use crate::say;

/// The combat damage a creature assigns.
pub fn hits_for(m: &Perm) -> i32 {
    if m.kw & TOUGH_HITS != 0 { m.t } else { m.p }
}
/// Colours as protection sees them: 32 for colourless.
fn seen_as(colors: u8) -> u8 {
    if colors == 0 { 32 } else { colors }
}

impl Game {
    // ---- what is attached
    fn wear(&self, i: usize) -> Option<&'static Equip> {
        self.def(self.bf[i].card).r.equip.as_ref().filter(|_| !self.bf[i].blank)
    }
    /// The colours this Aura protects from.
    fn guards(&self, i: usize) -> u8 {
        self.wear(i).map_or(0, |e| e.guards | self.bf[i].chosen)
    }
    /// Does the protection that Aura s gives let Aura or Equipment a stay?
    fn keeps(&self, s: usize, a: usize) -> bool {
        match self.wear(s).map_or("", |e| e.keeps.as_str()) {
            "self" => s == a,
            "mine" => self.bf[a].ctrl == self.bf[s].ctrl && self.bf[a].id <= self.bf[s].id,
            _ => false,
        }
    }
    fn other_aura(&self, target: u32, not: u32) -> bool {
        self.bf.iter().any(|m| m.attached == target && m.id != not && self.def(m.card).r.equip.as_ref().is_some_and(|e| e.aura.is_some()))
    }
    /// Takes off what may no longer be attached where it is.
    pub(super) fn loosen(&mut self) {
        loop {
            let mut fall = vec![];
            for i in 0..self.bf.len() {
                let m = &self.bf[i];
                if m.attached == 0 { continue }
                let (Some(e), Some(j)) = (&self.def(m.card).r.equip, self.idx(m.attached)) else { continue };
                let aura = e.aura.is_some() && (e.yours && self.bf[j].ctrl != m.ctrl || e.needs_aura && !self.other_aura(m.attached, m.id) || e.land && self.bf[j].types & LAND == 0);
                let off = |s: usize| self.bf[s].attached == m.attached && self.guards(s) & seen_as(e.colors) != 0 && !self.keeps(s, i);
                if aura || (0..self.bf.len()).any(off) { fall.push(i) }
            }
            if fall.is_empty() { return }
            for i in fall { self.bf[i].attached = 0 }
        }
    }
    /// The last part of `refresh`: what Auras give besides P/T and keywords.
    pub(super) fn worn_extras(&mut self) {
        for i in 0..self.bf.len() {
            if self.bf[i].attached == 0 { continue }
            let (Some(e), Some(j)) = (&self.def(self.bf[i].card).r.equip, self.idx(self.bf[i].attached)) else { continue };
            let (k, fresh) = (self.guards(i), self.bf[i].born == self.turn);
            let m = &mut self.bf[j];
            m.aprot |= k;
            m.gilded |= e.gild;
            if fresh { m.kw |= e.fresh_kw.0 }
        }
        for i in 0..self.bf.len() {
            if self.bf[i].attached == 0 || !self.wear(i).is_some_and(|e| e.tough_if_vigilant) { continue }
            if let Some(j) = self.idx(self.bf[i].attached) { if self.bf[j].kw & VIGILANCE != 0 { self.bf[j].kw |= TOUGH_HITS } }
        }
    }
    /// Has permanent i protection from a source like this?
    pub fn guarded(&self, i: usize, colors: u8, types: u8) -> bool {
        let m = &self.bf[i];
        (m.aprot | m.tprot) & seen_as(colors) != 0 || m.kw & PRO_CREATURES != 0 && types & CREATURE != 0
    }
    /// May this Aura be attached to permanent j (targeting aside)?
    pub fn wearable(&self, q: &Equip, j: usize, p: u8) -> bool {
        let m = &self.bf[j];
        (m.types & CREATURE != 0 || q.moon || q.land || q.gild) && self.fits_at(q.aura.as_ref().unwrap(), j, p, 0) && !self.guarded(j, q.colors, ENCHANTMENT)
            && (!q.needs_aura || self.other_aura(m.id, 0))
    }
    /// Umbra armor: the Aura is destroyed instead of the creature at i.
    pub(super) fn umbra_saves(&mut self, i: usize) -> bool {
        let id = self.bf[i].id;
        let Some(k) = (0..self.bf.len()).find(|&k| self.bf[k].attached == id && self.wear(k).is_some_and(|e| e.umbra)) else { return false };
        say!(self, "    {} saves {}", self.def(self.bf[k].card).name, self.def(self.bf[i].card).name);
        (self.bf[i].dmg, self.bf[i].deathtouched) = (0, false);
        if self.bf[k].kw & INDESTRUCTIBLE == 0 { self.leave(k, How::Destroy) }
        self.refresh();
        true
    }
    /// The same for lethal damage.
    pub(super) fn umbras(&mut self) {
        while let Some(i) = (0..self.bf.len()).find(|&i| {
            let m = &self.bf[i];
            m.types & CREATURE != 0 && m.t > 0 && m.kw & INDESTRUCTIBLE == 0 && (m.deathtouched || m.dmg >= m.t) && self.bf.iter().any(|a| a.attached == m.id && !a.blank && self.def(a.card).r.equip.as_ref().is_some_and(|e| e.umbra))
        }) { self.umbra_saves(i); }
    }
    /// Who takes damage that would be dealt to this player?
    pub fn takes_for(&self, q: u8) -> Option<u32> {
        if let Some(g) = self.pl[q as usize].grace.filter(|&g| self.idx(g).is_some()) { return Some(g) }
        self.bf.iter().find(|m| m.ctrl == q && m.attached != 0 && !m.blank && self.def(m.card).r.equip.as_ref().is_some_and(|e| e.pariah)).map(|m| m.attached)
    }
    /// The colour for "protection from the chosen color", tried one by one: the opponents' first, white, which usually throws
    /// off the player's own Auras, last.
    pub(super) fn choose_guard(&mut self, id: u32) {
        let p = self.bf[self.idx(id).unwrap()].ctrl;
        let k = match self.aura_color.take() {
            Some(k) => k,
            None => {
                let theirs = |k: u8| self.opps(p).iter().filter(|&&q| self.deck(q).colors >> k & 1 == 1).count() as i32
                    + self.bf.iter().filter(|m| m.ctrl != p && m.types & CREATURE != 0 && self.def(m.card).colors >> k & 1 == 1).count() as i32;
                let mut all: Vec<u8> = (0..5).collect();
                all.sort_by_key(|&k| (k == 0, -theirs(k)));
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(id) { g.bf[i].chosen = 1 << all[k] };
                let about = Some(self.bf[self.idx(id).unwrap()].card);
                1 << all[self.ask_each(p, "Protection from which colour?", about, 5, |_, k| Pick::Text(COLOUR_NAMES[all[k] as usize].into()), go)]
            }
        };
        let i = self.idx(id).unwrap();
        self.bf[i].chosen = k;
        say!(self, "    protection from {}", ["white", "blue", "black", "red", "green"][k.trailing_zeros() as usize]);
        self.refresh();
    }

    // ---- laws
    pub(super) fn find_laws(&mut self) {
        self.law = 0;
        for q in &mut self.pl { q.law = 0 }
        for i in 0..self.bf.len() {
            let l = self.def(self.bf[i].card).r.laws.0;
            if l == 0 || self.bf[i].blank { continue }
            self.law |= l & (OPP_TAPPED - 1);
            let theirs = l & !(OPP_TAPPED - 1);
            if theirs != 0 { for q in 0..self.pl.len() { if q as u8 != self.bf[i].ctrl { self.pl[q].law |= theirs } } }
        }
    }
    pub fn may_cast(&self, p: u8, card: CardId, from: Option<Place>) -> bool {
        let (l, q, creature) = (self.law, &self.pl[p as usize], self.def(card).types & CREATURE != 0);
        !(l & ONE_SPELL != 0 && q.cast_all > 0 || l & ONE_NONCREATURE != 0 && !creature && q.cast_non > 0
            || l & CAGED != 0 && matches!(from, Some(Place::Graveyard | Place::Library)) || l & JAILED != 0 && !creature && matches!(from, Some(Place::Graveyard | Place::Exile)))
    }
    /// A card that an effect would cast for free but can't: it stays where it was.
    pub(super) fn not_cast(&mut self, p: u8, card: CardId, owner: u8, after: After, from: Option<Place>) {
        if matches!(after, After::Nowhere) { return }
        say!(self, "    {} can't be cast", self.def(card).name);
        match from {
            None => self.pl[p as usize].hand.push(card),
            Some(Place::Graveyard) => self.pl[owner as usize].gy.push(card),
            _ => self.pl[owner as usize].gone.push(card),
        }
    }
    /// The card can't enter: it stays where it was, or is exiled (Containment Priest).
    pub(super) fn barred(&mut self, card: CardId, face_down: Option<CardId>, owner: u8, from: Option<Place>, cast: bool) -> bool {
        let real = self.def(face_down.unwrap_or(card));
        if real.token { return false }
        let card = face_down.unwrap_or(card);
        let creature = face_down.is_some() || real.types & CREATURE != 0;
        let caged = self.law & CAGED != 0 && real.types & CREATURE != 0 && matches!(from, Some(Place::Library | Place::Graveyard));
        if caged || self.law & JAILED != 0 && from == Some(Place::Graveyard) {
            say!(self, "    {} can't enter", real.name);
            if from == Some(Place::Graveyard) { self.pl[owner as usize].gy.push(card) } else { self.to_bottom(owner, vec![card]) }
            return true;
        }
        if self.law & PRIEST != 0 && creature && !cast {
            say!(self, "    {} is exiled instead", real.name);
            if self.deck(owner).commander == card { self.pl[owner as usize].cmd_zone = true } else { self.pl[owner as usize].gone.push(card) }
            return true;
        }
        false
    }
    pub(super) fn law_taps(&self, p: u8, types: u8) -> bool {
        let l = self.pl[p as usize].law;
        l & OPP_TAPPED != 0 && types & (ARTIFACT | CREATURE) != 0 || l & OPP_LANDS_TAPPED != 0 && types & LAND != 0 && types & BASIC == 0
    }
    /// To a player's graveyard, or into exile.
    pub(super) fn to_gy(&mut self, q: u8, card: CardId) {
        let q = &mut self.pl[q as usize];
        if self.law & NO_GRAVEYARD != 0 { q.gone.push(card) } else { q.gy.push(card) }
    }
    /// The part of the library that p may search (Aven Mindcensor: the top four).
    pub(super) fn search_from(&self, p: u8) -> usize {
        let q = &self.pl[p as usize];
        if q.law & OPP_TOP_FOUR != 0 { q.library.len().saturating_sub(4) } else { 0 }
    }
    /// A pilot's trial doesn't know which four these are.
    pub(super) fn before_search(&mut self, p: u8) {
        if self.hidden && self.pl[p as usize].law & OPP_TOP_FOUR != 0 && !self.top_known(p) { self.shuffle_library(p) }
    }
    pub(super) fn law_stops(&self, p: u8, c: &Combo) -> bool {
        self.law & c.stopped_by.0 != 0 || c.spell.as_ref().and_then(|s| self.db.index.get(s)).is_some_and(|&k| !self.may_cast(p, k, None))
    }
    /// Spells and abilities of opponents can't target this player.
    pub fn veiled(&self, q: u8) -> bool {
        self.pl[q as usize].hexed || self.has(q, |r| r.player_hexproof)
    }
    pub(super) fn toxic(&self, v: &View) -> i32 {
        let own = |blank: bool| if blank { 0 } else { self.def(v.card).r.toxic };
        self.idx(v.id).map_or(own(false), |i| own(self.bf[i].blank) + self.bf[i].ttoxic)
    }

    // ---- saving a creature
    /// The colour that protects permanent i from what is happening to it, if one does without throwing off its Auras.
    fn guard_for(&self, i: usize, keeps: &str) -> Option<u8> {
        let k = self.src_of?.0;
        let id = self.bf[i].id;
        let worn = self.bf.iter().filter(|m| m.attached == id).fold(0, |a, m| a | self.def(m.card).colors);
        let harmless = if keeps == "mine" { k } else { k & !worn };
        (harmless != 0).then(|| 1 << harmless.trailing_zeros())
    }
    /// Would this protective card in hand help permanent i against what is happening (`doom`, `sweep`, `src_of`)?
    pub(super) fn saves(&self, card: CardId, i: usize) -> bool {
        let r = &self.def(card).r;
        let kw = r.protect.0;
        let aura = r.equip.as_ref().filter(|q| q.aura.is_some());
        if let Some(q) = aura { if !self.wearable(q, i, self.bf[i].ctrl) || self.bf[i].kw & SHROUD != 0 { return false } } else if r.prevents.is_empty() && kw & HEXPROOF == 0 { return true }
        if r.flash_if.is_some() && !self.is_commander(&self.bf[i]) { return false }
        let tough = kw & INDESTRUCTIBLE != 0 && self.doom == Some(How::Destroy);
        if self.sweep { return tough }
        tough || kw & HEXPROOF != 0 || aura.is_some_and(|q| q.prot_choice && self.guard_for(i, &q.keeps).is_some())
    }
    /// An Aura cast in response to save this creature.
    pub(super) fn protect_aura(&mut self, q: u8, card: CardId, id: u32) {
        let e = self.def(card).r.equip.as_ref().unwrap();
        self.from_hand = true;
        self.aura_to = Some(id);
        self.aura_color = self.idx(id).filter(|_| e.prot_choice).and_then(|i| self.guard_for(i, &e.keeps));
        self.resolve_to(q, card, 0, false, q, After::Graveyard);
        self.aura_color = None;
        self.settle();
    }
    /// Restoration Magic, Surge of Salvation: what they do besides `protect`.
    pub(super) fn protect_more(&mut self, q: u8, card: CardId) {
        let r = &self.def(card).r;
        let mut all = !r.prevents.is_empty();
        if let Some(t) = r.tiers.iter().rev().find(|t| self.can_pay(q, &t.cost, None, 0)) {
            say!(self, "    for {} more", t.cost.mv());
            self.pay(q, &t.cost, None, 0);
            self.gain(q, t.life);
            all |= t.all;
        }
        if all { for m in self.bf.iter_mut().filter(|m| m.ctrl == q) { m.tkw |= r.protect.0 } }
        if !r.prevents.is_empty() {
            self.pl[q as usize].hexed = true;
            self.pl[q as usize].no_dmg = COLORS.iter().enumerate().filter(|(_, c)| r.prevents.contains(**c)).fold(0, |a, (i, _)| a | 1 << i);
        }
    }
    /// Mother of Runes and the like in response.
    pub(super) fn shelter(&mut self, id: u32) -> bool {
        let Some((act, color)) = self.sheltered(id) else { return false };
        let q = self.bf[self.idx(id).unwrap()].ctrl;
        say!(self, "  {} responds:", self.name(q));
        (self.aura_to, self.aura_color) = (Some(id), Some(color));
        self.act(q, act);
        (self.aura_to, self.aura_color) = (None, None);
        true
    }
    /// The ability that does it, and the colour.
    pub(super) fn sheltered(&self, id: u32) -> Option<(Action, u8)> {
        let (colors, _) = self.src_of?;
        let i = self.idx(id).unwrap();
        let q = self.bf[i].ctrl;
        if self.sweep || self.bf[i].types & CREATURE == 0 { return None }
        for m in self.bf.iter().filter(|m| m.ctrl == q && !m.tapped) {
            for (k, a) in self.def(m.card).r.act.iter().enumerate() {
                let Some(Fx::Shelter { f, colorless, skitter }) = a.fx.first() else { continue };
                if !self.fits(f, &self.view(i), q, m.id) || self.bf[i].kw & SHROUD != 0 { continue }
                let color = if *skitter { (colors != 0).then(|| 1 << colors.trailing_zeros()) } else if colors == 0 { colorless.then_some(32) } else { self.guard_for(i, "") };
                let act = Action::Ability(m.id, k as u8, 0);
                if let Some(color) = color.filter(|_| self.legal(q, act)) { return Some((act, color)) }
            }
        }
        None
    }

    // ---- effects
    /// Auras in p's library that could be attached to creature i now, each name once, the most promising first.
    pub fn fetchable(&self, p: u8, i: usize, mv: i32) -> Vec<CardId> {
        let names: Vec<CardId> = self.bf.iter().filter(|m| m.ctrl == p && self.def(m.card).r.equip.as_ref().is_some_and(|e| e.aura.is_some())).map(|m| m.card).collect();
        let mut l = self.pl[p as usize].library[self.search_from(p)..].to_vec();
        l.sort();
        l.dedup();
        l.retain(|&c| {
            let d = self.def(c);
            d.mv <= mv && !names.contains(&c) && d.r.equip.as_ref().is_some_and(|q| q.aura.is_some() && self.wearable(q, i, p))
        });
        let mut v: Vec<(f32, CardId)> = l.into_iter().map(|c| (self.aura_rank(p, i, c), c)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        v.into_iter().map(|x| x.1).collect()
    }
    /// A guess at what an Aura does for creature i, for the order of the trials.
    fn aura_rank(&self, p: u8, i: usize, card: CardId) -> f32 {
        let (m, q) = (&self.bf[i], self.def(card).r.equip.as_ref().unwrap());
        if q.harm || q.blank || q.gild { return -5.0 }
        let c = self.ctx(p, self.card_view(card, p));
        let new = q.kw.0 & !m.kw;
        let hit = hits_for(m).max(0) as f32;
        let mut v = 1.3 * self.num(&q.p, &c) as f32 + 0.3 * self.num(&q.t, &c) as f32;
        if new & DOUBLE != 0 { v += 0.8 * hit }
        if new & (FLYING | PRO_CREATURES) != 0 && m.kw & (FLYING | UNBLOCKABLE | PRO_CREATURES) == 0 { v += 1.0 + 0.5 * hit }
        if new & LIFELINK != 0 { v += 1.0 + 0.3 * hit }
        if new & (HEXPROOF | INDESTRUCTIBLE) != 0 { v += 2.0 }
        if q.umbra { v += 1.5 }
        v + 0.3 * self.def(card).engine
    }
    pub(super) fn apply_auras(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::FetchAura => {
                self.before_search(me);
                let Some(i) = self.idx(c.src.id) else { return self.shuffle_library(me) };
                let mut all = self.fetchable(me, i, c.it.mv);
                if self.depth > 0 { all.truncate(5) }
                let id = c.src.id;
                let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) {
                    let l = &mut g.pl[me as usize].library;
                    let at = l.iter().rposition(|&x| x == card).unwrap();
                    l.remove(at);
                    g.shuffle_library(me);
                    g.aura_to = Some(id);
                    g.place = Some(Place::Library);
                    g.enter(card, me, me, 0, false, false, None);
                    g.aura_to = None;
                } else { g.shuffle_library(me) };
                let k = if all.is_empty() { 0 } else { self.ask_by(me, "Attach which Aura from your library?", Some(c.src.card), all.len() + 1, |_, k| or_none(all.get(k).map(|&k| Pick::Card(k))), |g| g.try_strike(me, all.len() + 1, &go)) };
                if let Some(&card) = all.get(k) { say!(self, "    finds {}", self.def(card).name) }
                go(self, k);
            }
            Fx::Extort { cost } => {
                if !self.can_pay(me, cost, None, 0) || self.over { return }
                let go = |g: &mut Game, k: usize| if k == 1 {
                    g.pay(me, cost, None, 0);
                    let mut n = 0;
                    for q in g.opps(me) { g.pl[q as usize].life -= 1; n += 1 }
                    g.gain(me, n);
                };
                let pays = self.choose_may(me, "Pay for extort? (each opponent loses 1 life, you gain as much)", Some(c.src.card), |s| s.depth < 3 && s.active == me && {
                    let w = s.weights(me);
                    let v = [0, 1].map(|k| { let mut g = s.probe(); go(&mut g, k); g.settle(); g.score(me, &w) + g.prospects(me) });
                    v[1] > v[0]
                });
                if pays { say!(self, "    extort: each opponent loses 1 life"); go(self, 1) }
            }
            Fx::Shelter { f, colorless, skitter } => {
                let forced = self.aura_to.take().and_then(|t| self.idx(t));
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.fits_at(f, i, me, c.src.id) && g.targetable(i, me)).collect::<Vec<_>>();
                let about = Some(c.src.card);
                let i = match forced { Some(i) => Some(i), None => self.choose_perm(me, "Protect which creature?", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| g.aura_worth(a).total_cmp(&g.aura_worth(b)))) };
                let Some(i) = i else { return };
                let id = self.bf[i].id;
                let best = |g: &Game| {
                    // the colour of what could block it or fights it; its own white Auras stay
                    let worn = if *skitter { 0 } else { g.bf.iter().filter(|m| m.attached == id).fold(0, |a, m| a | g.def(m.card).colors) };
                    let mine = g.active == me;
                    let against = |k: u8| g.bf.iter().filter(|m| m.ctrl != me && m.types & CREATURE != 0 && seen_as(g.def(m.card).colors) & k != 0)
                        .filter(|m| if mine { g.can_block(m, g.bf[i].kw) } else { m.attacking.is_some() }).map(|m| 1 + m.p.max(0)).sum::<i32>();
                    let mut all: Vec<u8> = [2, 4, 8, 16, 1].into_iter().filter(|k| k & worn == 0).collect();
                    if *colorless { all.push(32) }
                    all.into_iter().rev().max_by_key(|&k| against(k)).unwrap_or(2)
                };
                let k: u8 = match self.aura_color.take() {
                    Some(k) => k,
                    None => 1 << self.ask_by(me, "From which colour?", about, 5 + *colorless as usize, |_, k| Pick::Text(COLOUR_NAMES[k].into()), |g| best(g).trailing_zeros() as usize),
                };
                say!(self, "    {} gets {} {}", self.def(self.bf[i].card).name, if *skitter { "toxic 1 and hexproof from" } else { "protection from" },
                     ["white", "blue", "black", "red", "green", "colourless"][k.trailing_zeros() as usize]);
                let m = &mut self.bf[i];
                if *skitter { m.tshun |= k; m.ttoxic += 1 } else { m.tprot |= k }
            }
            Fx::TakesDamage => if let Some(t) = self.idx(c.src.id).map(|i| self.bf[i].attached).filter(|&t| t != 0) { self.pl[me as usize].grace = Some(t) },
            Fx::Withdraw => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].attacking.is_some()).collect();
                let best = self.choose_perm(me, "Remove which attacker from combat?", Some(c.src.card), false, of, |g| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].attacking.is_some() && g.bf[i].blocked).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b))));
                if let Some(i) = best {
                    say!(self, "    {} leaves combat", self.def(self.bf[i].card).name);
                    (self.bf[i].attacking, self.bf[i].tapped, self.bf[i].blocked) = (None, false, false);
                }
            }
            Fx::Replenish => {
                if self.law & JAILED != 0 { return }
                let gy = std::mem::take(&mut self.pl[me as usize].gy);
                let (mut back, rest): (Vec<CardId>, Vec<CardId>) = gy.into_iter().partition(|&k| self.def(k).types & ENCHANTMENT != 0);
                self.pl[me as usize].gy = rest;
                // all at once: Auras can only enchant what is there already, so they come first; one that needs another Aura after those
                back.sort_by_key(|&k| self.def(k).r.equip.as_ref().map_or(2, |q| q.needs_aura as u8));
                let mut stay = vec![];
                for card in back {
                    let aura = self.def(card).r.equip.as_ref().filter(|q| q.aura.is_some());
                    if aura.is_some_and(|q| self.pick_aura_target(me, q, 0).is_none()) { stay.push(card); continue }
                    say!(self, "    returns {}", self.def(card).name);
                    self.place = Some(Place::Graveyard);
                    self.enter(card, me, me, 0, false, false, None);
                    self.refresh();
                }
                self.pl[me as usize].gy.extend(stay);
            }
            Fx::CurioReturn => {
                let types = c.it.types & PERMANENT;
                let mut all: Vec<(f32, CardId, u32)> = (0..self.bf.len()).filter(|&i| {
                    let m = &self.bf[i];
                    m.ctrl == me && m.id != c.it.id && m.types & types != 0 && !self.view(i).token
                }).map(|i| (self.perm_value(i), self.bf[i].card, self.bf[i].id)).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
                if !self.is_human(me) {
                    all.dedup_by_key(|x| x.1);
                    all.truncate(if self.depth > 0 { 4 } else { 10 });
                }
                if all.is_empty() || self.depth >= 3 || self.tired() { return }
                let go = |g: &mut Game, k: usize| if let Some(i) = k.checked_sub(1).and_then(|k| g.idx(all[k].2)) {
                    say!(g, "    {} returns to hand", g.def(g.bf[i].card).name);
                    g.leave(i, How::Bounce);
                };
                // against what the mana that is left buys with it
                let best = |s: &Game| {
                    let w = s.weights(me);
                    let v = |k: usize| { let mut g = s.probe(); go(&mut g, k); g.settle(); g.score(me, &w) + if g.active == me { g.prospects(me) } else { 0.0 } };
                    (0..=all.len().min(15)).map(|k| (v(k), k)).fold((f32::MIN, 0), |b, x| if x.0 > b.0 + 0.01 { x } else { b }).1
                };
                let k = self.ask_by(me, "Return which # to your hand?", Some(c.src.card), all.len() + 1, |_, k| or_none(k.checked_sub(1).map(|k| Pick::Perm(all[k].2))), best);
                go(self, k);
            }
            Fx::SacSelfThen { then } => {
                let src = c.src;
                let go = |g: &mut Game, k: usize| if let (1, Some(i)) = (k, g.idx(src.id)) {
                    say!(g, "    sacrifices {}", g.def(src.card).name);
                    g.leave(i, How::Sacrifice);
                    let mut c = g.ctx(me, src);
                    g.run(then, &mut c);
                };
                let title = self.titled(me, || format!("Sacrifice {} for: {}?", self.def(src.card).name, self.words(then)));
                let k = self.ask_each(me, &title, Some(src.card), 2, |_, k| no_yes(k), go);
                go(self, k);
            }
            Fx::PayFor { cost, then } => {
                if !self.can_pay(me, cost, None, 0) { return }
                let (src, it, that) = (c.src, c.it, c.that);
                let go = |g: &mut Game, k: usize| if k == 1 {
                    g.pay(me, cost, None, 0);
                    let mut c = Ctx { it, that, ..g.ctx(me, src) };
                    g.run(then, &mut c);
                };
                let title = self.titled(me, || format!("Pay {} for: {}?", cost_text(cost), self.words(then)));
                let k = self.ask_each(me, &title, Some(src.card), 2, |_, k| no_yes(k), go);
                go(self, k);
            }
            Fx::AttachIt => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let best = self.choose_perm(me, "Attach it to which creature?", Some(c.it.card), true, of, |g| of(g).into_iter().max_by(|&a, &b| g.aura_worth(a).total_cmp(&g.aura_worth(b))));
                if let (Some(j), Some(i)) = (best, self.idx(c.it.id)) { self.bf[i].attached = self.bf[j].id }
            }
            Fx::GyToBottom => {
                let gy = self.pl[me as usize].gy.clone();
                if let Some(k) = self.choose_seen(me, "Put which card on the bottom of your library?", Some(c.src.card), false, &gy, |_, _| true, |g| (0..gy.len()).max_by_key(|&k| (g.def(gy[k]).r.equip.is_some(), g.def(gy[k]).mv))) {
                    let card = self.pl[me as usize].gy.remove(k);
                    say!(self, "    {} goes to the bottom of the library", self.def(card).name);
                    self.to_bottom(me, vec![card]);
                }
            }
            _ => unreachable!(),
        }
    }
}
#[cfg(test)]
impl Game {
    pub fn attach_next(&mut self, id: u32) { self.aura_to = Some(id) }
    /// a harmful spell of `by` aims at permanent i (`src_of`: what it is); None: it does nothing
    pub fn aimed_at(&mut self, i: usize, by: u8) -> Option<usize> { self.targeted(i, by) }
    pub fn broken(&mut self, p: u8, ids: &[u32]) -> bool { self.breaks(p, ids, &|_, _| true) }
    pub fn cast_for_free(&mut self, p: u8, card: CardId) { self.cast_free(p, card, p, After::Graveyard, false, false) }
    pub fn castable_from(&self, p: u8, name: &str, z: Place) -> bool { self.may_cast(p, self.db.index[name], Some(z)) }
}
