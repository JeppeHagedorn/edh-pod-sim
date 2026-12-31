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
        self.wear(i).map_or(0, |e| e.guards | if e.prot_choice { self.bf[i].chosen } else { 0 } | if e.alien { !self.deck(self.bf[i].ctrl).colors & 31 } else { 0 })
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
        types != 0 && m.types & CREATURE != 0 && self.shuns_kind(m.ctrl, types) ||
        // --- names4
        self.shut_to(i, types) ||
        self.any.named && types & (INSTANT | SORCERY) != 0 && self.bf.iter().any(|a| a.attached == m.id && !a.blank && self.def(a.card).r.equip.as_ref().is_some_and(|q| q.wards.as_ref().is_some_and(|f| f.0.iter().any(|f| f.types & types != 0)))) ||
        (m.aprot | m.tprot) & seen_as(colors) != 0 || m.kw & PRO_CREATURES != 0 && types & CREATURE != 0
            // --- sephiroth (from multicolored: its controller's own sources as well)
            // --- late (what the card itself says, and what others give it)
            || !m.blank && self.def(m.card).r.prot_from.as_ref().is_some_and(|f| self.kind_of_source(i, f, colors, types))
            || self.any.late && self.lent_prot(m).any(|f| self.kind_of_source(i, f, colors, types))
            || colors.count_ones() > 1 && self.any.cells && !m.blank && self.def(m.card).r.prot_from.as_ref().is_some_and(|f| f.0.iter().any(|f| f.multi))
    }
    /// May this Aura be attached to permanent j (targeting aside)?
    pub fn wearable(&self, q: &Equip, j: usize, p: u8) -> bool {
        let m = &self.bf[j];
        // (--- xyris and ivy: Wild Growth and Utopia Sprawl, whose target may be chosen before they resolve)
        let ground = m.types & LAND != 0 && q.aura.as_ref().unwrap().0.iter().all(|f| f.types & LAND != 0 || f.sub == self.db.forest);
        (m.types & CREATURE != 0 || q.moon || q.land || q.gild || q.any || ground) && self.fits_at(q.aura.as_ref().unwrap(), j, p, 0) && !self.guarded(j, q.colors, ENCHANTMENT)
            && (!q.needs_aura || self.other_aura(m.id, 0))
    }
    /// Umbra armor: the Aura is destroyed instead of the creature at i.
    pub(super) fn umbra_saves(&mut self, i: usize) -> bool {
        let id = self.bf[i].id;
        let Some(k) = (0..self.bf.len()).find(|&k| self.bf[k].attached == id && self.wear(k).is_some_and(|e| e.umbra || e.aura.is_some() && self.umbra_mystic(i))) else { return false };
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
            m.types & CREATURE != 0 && m.t > 0 && m.kw & INDESTRUCTIBLE == 0 && (m.deathtouched || m.dmg >= m.t) && self.bf.iter().any(|a| a.attached == m.id && !a.blank && self.def(a.card).r.equip.as_ref().is_some_and(|e| e.umbra || e.aura.is_some() && self.umbra_mystic(i)))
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
        let given = self.aura_color.take();
        let k = match given {
            Some(k) if !self.asks_color(p, id) => k,
            _ => {
                let theirs = |k: u8| self.opps(p).iter().filter(|&&q| self.deck(q).colors >> k & 1 == 1).count() as i32
                    + self.bf.iter().filter(|m| m.ctrl != p && m.types & CREATURE != 0 && self.def(m.card).colors >> k & 1 == 1).count() as i32;
                let mut all: Vec<u8> = (0..5).collect();
                all.sort_by_key(|&k| (k == 0, -theirs(k)));
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(id) { g.bf[i].chosen = 1 << all[k] };
                let about = Some(self.bf[self.idx(id).unwrap()].card);
                1 << all[self.ask_by(p, "Protection from which colour?", about, 5, |_, k| Pick::Text(COLOUR_NAMES[all[k] as usize].into()), |g| given.and_then(|c| all.iter().position(|&k| 1 << k == c)).unwrap_or_else(|| g.try_each(p, 5, go)))]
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
    pub fn may_cast(&self, p: u8, card: CardId, from: Option<Place>) -> bool { self.may_cast_for(p, card, from, 0) }
    /// The same with this X.
    pub(crate) fn may_cast_for(&self, p: u8, card: CardId, from: Option<Place>, x: i32) -> bool {
        let (l, q, creature) = (self.law, &self.pl[p as usize], self.def(card).types & CREATURE != 0);
        !(l & ONE_SPELL != 0 && q.cast_all > 0 || l & ONE_NONCREATURE != 0 && !creature && q.cast_non > 0
            || l & CAGED != 0 && matches!(from, Some(Place::Graveyard | Place::Library)) || l & JAILED != 0 && !creature && matches!(from, Some(Place::Graveyard | Place::Exile))
            // --- vren
            || q.hushed != 0 && !creature
            // --- named3
            || self.any.named && self.one_more_no(p, card)
            // --- named5
            || self.any.named && self.unspoken(p, card)
            // --- staples
            || self.any.staples && self.banned(p, card, from, x) || q.sealed)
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
    pub(super) fn barred(&mut self, card: CardId, face_down: Option<CardId>, back_of: Option<CardId>, owner: u8, from: Option<Place>, cast: bool) -> bool {
        // (what counts where it comes from is the front of a card that enters with its back up)
        let creature = face_down.is_some() || self.def(card).types & CREATURE != 0;
        let card = face_down.or(back_of).unwrap_or(card);
        let real = self.def(card);
        if real.token { return false }
        let caged = self.law & CAGED != 0 && real.types & CREATURE != 0 && matches!(from, Some(Place::Library | Place::Graveyard));
        if caged || self.law & JAILED != 0 && from == Some(Place::Graveyard) {
            say!(self, "    {} can't enter", real.name);
            if from == Some(Place::Graveyard) { self.pl[owner as usize].gy.push(card) } else { self.to_bottom(owner, vec![card]) }
            return true;
        }
        if self.law & PRIEST != 0 && creature && !cast {
            say!(self, "    {} is exiled instead", real.name);
            if self.deck(owner).leads(card) { self.go_home(owner, card) } else { self.pl[owner as usize].gone.push(card) }
            return true;
        }
        false
    }
    pub(super) fn law_taps(&self, p: u8, types: u8) -> bool {
        let l = self.pl[p as usize].law;
        l & OPP_CREATURES_TAPPED != 0 && types & CREATURE != 0 || l & OPP_TAPPED != 0 && types & (ARTIFACT | CREATURE) != 0 || l & OPP_LANDS_TAPPED != 0 && types & LAND != 0 && types & BASIC == 0
    }
    /// To a player's graveyard, or into exile.
    pub(super) fn to_gy(&mut self, q: u8, card: CardId) {
        let owner = q;
        // --- events
        if self.any.events && self.kept_out(q, card) { return }
        // --- staples
        if self.any.mills { self.sinks(q, card) }
        // --- names2
        if self.named.cellar.contains(&q) { return self.pl[q as usize].gone.push(card) }
        // --- named
        if self.any.named && self.law & NO_GRAVEYARD == 0 { if let Some((p, id)) = self.devourer(q, q) { return self.devour_card(p, id, q, card) } }
        // --- names4
        if self.leylined(q) { return self.pl[q as usize].gone.push(card) }
        // --- vren
        if self.law & NO_GRAVEYARD == 0 && self.voids(q) {
            let veiling = self.veiling;
            let q = &mut self.pl[q as usize];
            if veiling { q.voided += 1; q.gone.push(card) } else { q.void.push(card) }
            return;
        }
        let q = &mut self.pl[q as usize];
        if self.law & NO_GRAVEYARD != 0 { q.gone.push(card) } else { q.gy.push(card) }
        // --- blocks
        if self.any.past && self.law & NO_GRAVEYARD == 0 { self.buried(owner, card) }
    }
    /// The part of the library that p may search (Aven Mindcensor: the top four).
    pub(super) fn search_from(&self, p: u8) -> usize { self.search_in(p, p) }
    /// The part of q's library that p may search.
    pub(super) fn search_in(&self, p: u8, q: u8) -> usize { if self.pl[p as usize].law & OPP_TOP_FOUR != 0 { self.pl[q as usize].library.len().saturating_sub(4) } else { 0 } }
    /// A pilot's trial doesn't know which four these are.
    pub(super) fn before_search(&mut self, p: u8) { self.before_search_in(p, p) }
    pub(super) fn before_search_in(&mut self, p: u8, q: u8) {
        if self.hidden && self.pl[p as usize].law & OPP_TOP_FOUR != 0 && !self.top_known(q) { self.shuffle_library(q) }
    }
    pub(crate) fn law_stops(&self, p: u8, c: &Combo) -> bool {
        let s = c.stopped_by.0;
        s != 0 && ((self.law | self.pl[p as usize].law) & s != 0 || s & QUIET != 0 && self.hushed(p) || s & TOTEM != 0 && self.totem() || s & STONY != 0 && self.rodded(p))
            || c.casts.len() > 1 && self.law & ONE_SPELL != 0 || c.recast && !self.may_cast(p, c.need[0].cards[0], Some(Place::Graveyard))
    }
    /// Creatures that enter don't trigger p's abilities (Torpor Orb, an opponent's Elesh Norn; Doorkeeper Thrull is a law).
    fn hushed(&self, p: u8) -> bool {
        self.bf.iter().any(|m| !m.blank && { let r = &self.def(m.card).r; r.quiet_entries || r.enter_mute && m.ctrl != p })
    }
    /// Spells and abilities of opponents can't target this player.
    pub fn veiled(&self, q: u8) -> bool {
        self.pl[q as usize].hexed || self.pl[q as usize].aegis.is_some() || self.pl[q as usize].haven || self.has(q, |r| r.player_hexproof)
    }
    pub(crate) fn toxic(&self, v: &View) -> i32 {
        let own = |blank: bool| if blank { 0 } else { self.def(v.card).r.toxic };
        self.idx(v.id).map_or(own(false), |i| own(self.bf[i].blank) + self.bf[i].ttoxic + /* --- names4 */ self.lent_toxic(i))
    }

    // ---- saving a creature
    /// The colour that protects permanent i from what is happening to it, if one does without throwing off its Auras
    /// (`at_any_cost`: or with).
    fn guard_for(&self, i: usize, keeps: &str, at_any_cost: bool) -> Option<u8> {
        let k = self.src_of?.0;
        let id = self.bf[i].id;
        let worn = self.bf.iter().filter(|m| m.attached == id).fold(0, |a, m| a | self.def(m.card).colors);
        let mut harmless = if keeps == "mine" { k } else { k & !worn };
        // it would leave the battlefield, and they would go with it
        if harmless == 0 && at_any_cost && self.doom.is_some() && (self.hurt == 0 || self.hurt >= self.bf[i].t - self.bf[i].dmg) { harmless = k }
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
        if self.sweep { return tough || self.phases_out(card) }
        tough || kw & HEXPROOF != 0 || aura.is_some_and(|q| q.prot_choice && self.guard_for(i, &q.keeps, true).is_some())
    }
    /// Would this Aura, put onto permanent i now, stop what is happening to it?
    fn stops(&self, card: CardId, i: usize) -> bool {
        let m = &self.bf[i];
        let Some(q) = self.def(card).r.equip.as_ref().filter(|q| q.aura.is_some() && !q.harm && !q.blank && !q.gild && self.wearable(q, i, m.ctrl)) else { return false };
        let kw = q.kw.0 | q.fresh_kw.0;
        if self.doom == Some(How::Destroy) && (kw & INDESTRUCTIBLE != 0 || q.umbra) { return true }
        if self.hurt > 0 && self.hurt + m.dmg < m.t + self.num(&q.t, &self.ctx(m.ctrl, self.card_view(card, m.ctrl))) { return true }
        if self.sweep && (self.hurt == 0 || self.doom.is_none()) { return false }
        !self.sweep && kw & (HEXPROOF | SHROUD) != 0 || self.src_of.is_some_and(|(k, _)| q.guards & seen_as(k) != 0) || q.prot_choice && self.guard_for(i, &q.keeps, true).is_some()
    }
    /// Something is about to happen to a creature that searches for Auras: with one that can be cast now, its controller finds
    /// the answer in the library, unless a card in hand is one already. The trigger resolves before the spell responded to.
    pub(super) fn find_answer(&mut self, q: u8, id: u32) -> bool {
        let Some(src) = self.src_of else { return false };
        for _ in 0..3 {
            let Some(i) = self.idx(id) else { return true };
            if self.bf[i].blank || !self.def(self.bf[i].card).r.voltron { return false }
            if self.is_safe(i) { return true }
            let all = self.finders(q, i);
            let Some(h) = self.best_finder(q, id, &all) else { return false };
            self.peril = Some((id, src));
            self.protect(q, h, id);
            self.peril = None;
            self.src_of = Some(src);
            // (countered: once more)
        }
        true
    }
    /// The cards in q's hand that can be cast now and stop what is happening to creature i, or find what does.
    pub(super) fn finders(&self, q: u8, i: usize) -> Vec<usize> {
        if self.src_of.is_none() || self.bf[i].blank || !self.def(self.bf[i].card).r.voltron || self.is_safe(i) { return vec![] }
        let hand = &self.pl[q as usize].hand;
        let mut found: Vec<Option<bool>> = vec![];
        let mut all: Vec<usize> = (0..hand.len()).filter(|&h| {
            let d = self.def(hand[h]);
            let aura = d.r.equip.as_ref().is_some_and(|e| e.aura.is_some());
            if !(aura || d.r.protect.0 != 0 && d.r.veil.is_empty() && d.r.protect_f.as_ref().map_or(true, |f| self.fits(f, &self.view(i), q, 0))) || !self.at_once(q, h, i) { return false }
            if d.r.protect.0 != 0 && self.saves(hand[h], i) || aura && self.stops(hand[h], i) && self.targetable(i, q) { return true }
            if !aura { return false }
            let mv = d.mv.max(0) as usize;
            if found.len() <= mv { found.resize(mv + 1, None) }
            let out = *found[mv].get_or_insert_with(|| self.fetchable(q, i, d.mv).into_iter().any(|c| c != hand[h] && self.stops(c, i)));
            out && self.legal(q, Action::Cast(From::Hand(h), 0))
        }).collect();
        all.dedup_by_key(|h| hand[*h]);
        all
    }
    /// The one of them after which q is best off.
    pub(super) fn best_finder(&self, q: u8, id: u32, all: &[usize]) -> Option<usize> {
        if all.len() < 2 { return all.first().copied() }
        let w = self.weights(q);
        let v: Vec<f32> = all.iter().map(|&h| { let mut g = self.probe(); g.peril = self.src_of.map(|s| (id, s)); g.protect(q, h, id); g.settle(); g.score(q, &w) }).collect();
        Some(all[(0..v.len()).fold(0, |b, k| if v[k] > v[b] { k } else { b })])
    }
    /// The person is asked for the colour, with the pilot's as the hint, when what threatens the creature has several.
    fn asks_color(&self, p: u8, id: u32) -> bool {
        self.is_human(p) && self.peril.is_some_and(|(x, (k, _))| x == id && k.count_ones() > 1)
    }
    /// Can q cast this card from hand at instant speed for permanent i?
    fn at_once(&self, q: u8, h: usize, i: usize) -> bool {
        let c = self.pl[q as usize].hand[h];
        let d = self.def(c);
        (d.types & INSTANT != 0 || self.quick(q, c) || d.r.flash_if.is_some() && self.is_commander(&self.bf[i])) && self.legal(q, Action::Cast(From::Hand(h), 0))
    }
    /// Has this Aura flash, or does something give it flash?
    pub(crate) fn quick(&self, q: u8, c: CardId) -> bool {
        let d = self.def(c);
        d.kw & FLASH != 0 || self.flashes_by(q, c) || self.late_flash(q) || self.bf.iter().any(|m| m.ctrl == q && !m.blank && self.def(m.card).r.give_flash.as_ref().is_some_and(|g| self.fits(g, &self.card_view(c, q), q, 0)))
    }
    /// Does what is on permanent i already stop what is happening to it?
    pub(super) fn is_safe(&self, i: usize) -> bool {
        let m = &self.bf[i];
        if self.doom == Some(How::Destroy) && (m.kw & INDESTRUCTIBLE != 0 || self.bf.iter().any(|a| a.attached == m.id && self.wear(self.idx(a.id).unwrap()).is_some_and(|e| e.umbra))) { return true }
        if self.hurt > 0 && self.hurt + m.dmg < m.t { return true }
        if self.sweep && (self.hurt == 0 || self.doom.is_none()) { return false }
        self.src_of.is_some_and(|(k, t)| self.guarded(i, k, t)) || !self.sweep && (m.kw & (HEXPROOF | SHROUD) != 0 || self.src_of.is_some_and(|(k, _)| m.tshun & k != 0))
    }
    /// Damage n to each of these creatures (`doom`), or -n toughness: those that search for Auras look for a way out.
    pub(super) fn brace(&mut self, ids: &[u32], n: i32, doom: Option<How>) {
        if self.depth > 0 || n <= 0 { return }
        for &id in ids {
            // (a person has been asked: `human_wipe`)
            let Some(i) = self.idx(id).filter(|&i| self.def(self.bf[i].card).r.voltron && !self.is_human(self.bf[i].ctrl)) else { continue };
            (self.doom, self.hurt, self.sweep) = (doom, n, true);
            self.find_answer(self.bf[i].ctrl, id);
            (self.doom, self.hurt, self.sweep) = (None, 0, false);
        }
    }
    /// An Aura cast in response to save this creature.
    pub(super) fn protect_aura(&mut self, q: u8, card: CardId, id: u32) {
        let e = self.def(card).r.equip.as_ref().unwrap();
        self.from_hand = true;
        let own = !(e.harm || e.blank || e.gild || e.land || e.pariah) && self.idx(id).is_some_and(|i| self.wearable(e, i, q));
        self.aura_to = own.then_some(id);
        self.aura_color = self.idx(id).filter(|_| e.prot_choice).and_then(|i| self.guard_for(i, &e.keeps, true));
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
        if all { for m in self.bf.iter_mut().filter(|m| m.ctrl == q) { m.lend(r.protect.0, false) } }
        if !r.prevents.is_empty() {
            self.pl[q as usize].hexed = true;
            self.pl[q as usize].no_dmg = COLORS.iter().enumerate().filter(|(_, c)| r.prevents.contains(**c)).fold(0, |a, (i, _)| a | 1 << i);
        }
    }
    /// Mother of Runes and the like in response.
    pub(super) fn shelter(&mut self, id: u32, at_any_cost: bool) -> bool {
        let Some((act, color)) = self.sheltered(id, at_any_cost) else { return false };
        let q = self.bf[self.idx(id).unwrap()].ctrl;
        say!(self, "  {} responds:", self.name(q));
        (self.aura_to, self.aura_color) = (Some(id), Some(color));
        self.act(q, act);
        (self.aura_to, self.aura_color) = (None, None);
        true
    }
    /// The ability that does it, and the colour.
    pub(super) fn sheltered(&self, id: u32, at_any_cost: bool) -> Option<(Action, u8)> {
        let (colors, _) = self.src_of?;
        let i = self.idx(id).unwrap();
        let q = self.bf[i].ctrl;
        if self.sweep || self.bf[i].types & CREATURE == 0 { return None }
        for m in self.bf.iter().filter(|m| m.ctrl == q && !m.tapped) {
            for (k, a) in self.def(m.card).r.act.iter().enumerate() {
                let Some(Fx::Shelter { f, colorless, skitter }) = a.fx.first() else { continue };
                if !self.fits(f, &self.view(i), q, m.id) || self.bf[i].kw & SHROUD != 0 { continue }
                let color = if *skitter { (colors != 0).then(|| 1 << colors.trailing_zeros()) } else if colors == 0 { colorless.then_some(32) } else { self.guard_for(i, "", at_any_cost) };
                let act = Action::Ability(m.id, k as u8, 0);
                if let Some(color) = color.filter(|_| self.legal(q, act)) { return Some((act, color)) }
            }
        }
        // --- staples (a card in hand, for what is worth one)
        if !self.any.arms || self.side(i) != q || self.perm_value(i) < 4.0 && !self.is_commander(&self.bf[i]) || self.bf[i].kw & SHROUD != 0 || colors == 0 { return None }
        for (k, &c) in self.pl[q as usize].hand.iter().enumerate() {
            let Some(Fx::Shelter { f, .. }) = self.def(c).r.spell.first() else { continue };
            let act = Action::Cast(From::Hand(k), 0);
            if !self.fits(f, &self.view(i), q, 0) || !self.legal(q, act) { continue }
            if let Some(color) = self.guard_for(i, "", at_any_cost) { return Some((act, color)) }
        }
        None
    }

    /// The permanent of p's that searches for Auras.
    pub(crate) fn seeker(&self, p: u8) -> Option<usize> {
        self.bf.iter().position(|m| m.ctrl == p && !m.blank && self.def(m.card).r.voltron)
    }
    /// How much of the removal that p's living opponents may have protection from these colours stops, 0 to 1. It goes by what everybody can see: the
    /// colours of their commanders and of what they control. White and black have the most of it, green the least.
    pub(crate) fn covered(&self, p: u8, guards: u8) -> f32 {
        const MUCH: [f32; 6] = [1.3, 0.8, 1.2, 1.0, 0.5, 1.0];
        let weigh = |k: u8| (0..6).filter(|c| k >> c & 1 == 1).map(|c| MUCH[c]).sum::<f32>();
        let opps = self.opps(p);
        opps.iter().map(|&q| {
            let k = seen_as(self.bf.iter().filter(|m| m.ctrl == q).fold(self.deck(q).colors, |k, m| k | self.def(m.card).colors));
            weigh(k & guards) / weigh(k)
        }).sum::<f32>() / opps.len().max(1) as f32
    }
    /// How much of what could happen to creature i nothing covers yet, 0.85 at most. `held`: these cards in hand are ready to answer.
    /// Each further shield covers only what the others leave open, so that speed and protection balance.
    fn exposed(&self, p: u8, i: usize, held: usize) -> f32 {
        let m = &self.bf[i];
        // removal that destroys / other removal, both aimed; sweepers
        let (mut hit, mut out, mut sweep) = (0.35f32, 0.3f32, 0.2f32);
        let (mut brief, mut umbra) = (false, false);
        for (k, a) in self.bf.iter().enumerate().filter(|x| x.1.attached == m.id) {
            if let Some(e) = self.wear(k) { umbra |= e.umbra; brief |= a.born == self.turn && e.fresh_kw.0 != 0 }
        }
        if m.kw & (HEXPROOF | SHROUD) != 0 && !brief { (hit, out) = (0.0, 0.0) }
        if m.aprot != 0 {
            let seen = self.covered(p, m.aprot);
            hit *= 1.0 - 0.9 * seen;
            out *= 1.0 - 0.9 * seen;
        }
        if m.kw & INDESTRUCTIBLE != 0 { (hit, sweep) = (0.0, 0.0) }
        if umbra { hit *= 0.2; sweep *= 0.2 }
        for _ in 0..held { hit *= 0.4; out *= 0.4; sweep *= 0.7 }
        hit + out + sweep
    }
    /// How many cards in p's hand can answer to something, with the mana there is; one not counted.
    fn shields(&self, p: u8, but: Option<CardId>) -> usize {
        let hand = &self.pl[p as usize].hand;
        let not = but.and_then(|c| hand.iter().position(|&x| x == c));
        let mut ready: Vec<i32> = hand.iter().enumerate().filter(|x| Some(x.0) != not).map(|(_, &c)| (c, self.def(c)))
            .filter(|(_, d)| self.can_pay(p, &d.cost, None, 0))
            .filter(|(c, d)| d.r.protect.0 != 0 || d.r.equip.as_ref().is_some_and(|e| e.aura.is_some()) && self.quick(p, *c)).map(|x| x.1.mv).collect();
        if ready.is_empty() { return 0 }
        let mut mana = self.mana_available(p) - not.map_or(0, |k| self.def(hand[k]).mv);
        ready.sort();
        ready.into_iter().take_while(|mv| { mana -= mv; mana >= 0 }).count()
    }
    /// What the safety of the creature that p's game rests on is worth, and its speed. The more it wears, the more is lost with it.
    pub(crate) fn guard_worth(&self, p: u8) -> f32 {
        let Some(i) = self.seeker(p) else { return 0.0 };
        // (before its own turn the mana comes back in any case)
        let held = if self.last_end(p) { 0 } else { self.shields(p, None) };
        0.4 * self.creature_value(i) * (0.85 - self.exposed(p, i, held)) + 8.0 * self.clock(p, i)
    }
    /// The end of the turn before p's.
    pub(crate) fn last_end(&self, p: u8) -> bool {
        self.end_step && self.extra_turns.is_empty() && self.opps(self.active).first() == Some(&p)
    }
    /// An Aura that can be cast later just as well, and until then could find the answer to something: what casting it now (before or
    /// in this combat) must gain over casting it after combat. None: any gain will do.
    pub(crate) fn patience(&self, p: u8, a: Action) -> Option<f32> {
        if !self.any.voltron { return None }
        let Action::Cast(f @ From::Hand(_), _) = a else { return None };
        let c = self.from_card(p, f)?;
        let d = self.def(c);
        if !d.r.equip.as_ref().is_some_and(|e| e.aura.is_some()) { return None }
        // she isn't there: with her it will be two Auras
        let Some(i) = self.seeker(p) else {
            if !self.def(self.deck(p).commander).r.voltron { return None }
            // removal doesn't wait for her if she isn't coming soon, or if her player may not live to see it
            if d.r.trig.iter().any(|t| t.on == Ev::EnterSelf && matches!(t.fx.first(), Some(Fx::Remove { how: How::ExileUntil, .. }))) {
                let k = self.deck(p).commander;
                let from = self.held_lead(p).map_or(From::Cmd, From::Hand);
                let soon = self.from_card(p, from) == Some(k) && self.spell_cost(p, k, from, 1).mv() <= self.bf.iter().enumerate().filter(|x| x.1.ctrl == p).map(|x| self.mana_at(x.0)).sum::<i32>() + 1;
                if !soon || self.danger(p) >= 8.0 { return None }
            }
            return Some(3.0);
        };
        if self.last_end(p) || !(self.quick(p, c) || d.r.flash_if.is_some() && self.is_commander(&self.bf[i])) { return None }
        // there must be something to find, or it is an answer itself
        let shield = |c: CardId| { let r = &self.def(c).r; r.equip.as_ref().is_some_and(|q| q.umbra || q.prot_choice || q.guards & !self.bf[i].aprot != 0 || (q.kw.0 | q.fresh_kw.0) & (HEXPROOF | INDESTRUCTIBLE) != 0) };
        if !shield(c) && !self.fetchable(p, i, d.mv).into_iter().any(shield) { return None }
        // (Flickering Ward comes and goes: it protects her in between)
        if d.r.act.iter().any(|a| a.bounce) { return None }
        let n = self.shields(p, Some(c));
        Some(self.creature_value(i) * (self.exposed(p, i, n) - self.exposed(p, i, n + 1)))
    }
    /// Takes a protection off (Flickering Ward returns to hand) without the mana to cast it again now.
    pub(crate) fn strips(&self, p: u8, a: Action) -> bool {
        let Action::Ability(id, k, _) = a else { return false };
        let Some(i) = self.idx(id).filter(|&i| self.bf[i].attached != 0 && self.def(self.bf[i].card).r.equip.as_ref().is_some_and(|e| e.prot_choice)) else { return false };
        if !self.acts(&self.bf[i]).get(k as usize).is_some_and(|a| a.bounce) || self.last_end(p) { return false }
        let card = self.bf[i].card;
        let mut g = self.probe();
        g.act(p, a);
        !g.over && !g.pl[p as usize].hand.iter().position(|&c| c == card).is_some_and(|h| g.legal(p, Action::Cast(From::Hand(h), 0)))
    }
    /// Is this Aura better kept for now, with the mana for it?
    pub(crate) fn keep_for_later(&self, p: u8, gain: f32, a: Action) -> bool {
        let Some(least) = self.patience(p, a) else { return false };
        if self.seeker(p).is_none() { return gain < least }
        if !self.attack_ahead() { return true }
        let w = self.weights(p);
        let mut now = self.probe();
        now.act(p, a);
        now.attack_now();
        if now.over { return false }
        let mut then = self.probe();
        then.attack_now();
        // (an attack can cost mana)
        if then.over { return true }
        if !then.legal(p, a) { return false }
        then.act(p, a);
        now.score(p, &w) < then.score(p, &w) + least
    }
    /// How fast creature i kills: for each opponent one over the hits it takes (21 from a commander, or all of their life), a third of
    /// that if something of theirs can block it. Power beyond the next number of hits counts for nothing.
    fn clock(&self, p: u8, i: usize) -> f32 {
        let m = &self.bf[i];
        let d = (hits_for(m) - if m.kw & TOUGH_HITS != 0 { m.tt } else { m.tp }) * if m.kw & DOUBLE != 0 { 2 } else { 1 };
        if d <= 0 || m.kw & (MUTE | CANT_ATTACK) != 0 { return 0.0 }
        let opps = self.opps(p);
        let com = self.is_commander(m);
        opps.iter().map(|&q| {
            let o = &self.pl[q as usize];
            let need = if com { o.life.min(21 - self.led_so_far(q, m)) } else { o.life }.max(1);
            let held = m.kw & TRAMPLE == 0 && self.bf.iter().any(|b| b.ctrl == q && b.types & CREATURE != 0 && self.may_block(b, m));
            (if held { 0.35 } else { 1.0 }) / ((need + d - 1) / d) as f32
        }).sum::<f32>() / opps.len().max(1) as f32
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
        // the more of the table's colours it adds, the better; a colour of choice adds the best one
        let now = self.covered(p, m.aprot);
        let adds = if q.prot_choice { (1..5).map(|k| self.covered(p, m.aprot | 1 << k)).fold(0.0, f32::max) } else { self.covered(p, m.aprot | q.guards) } - now;
        v += 5.0 * adds;
        v + 0.3 * self.def(card).engine
    }
    pub(super) fn apply_auras(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::FetchAura => {
                self.before_search(me);
                let Some(i) = self.idx(c.src.id) else { return self.shuffle_library(me) };
                let mut all = self.fetchable(me, i, c.it.mv);
                let mut good: Vec<CardId> = vec![];
                if let Some((_, src)) = self.peril.filter(|x| x.0 == c.src.id) {
                    // in response to something: what stops it, if nothing does yet
                    let was = self.src_of.replace(src);
                    if !self.is_safe(i) {
                        good = all.iter().copied().filter(|&k| self.stops(k, i)).collect();
                        if !good.is_empty() && !self.is_human(me) { all.clone_from(&good) }
                    }
                    self.src_of = was;
                }
                let answer = !good.is_empty();
                if self.depth > 0 { all.truncate(5); good.truncate(5) }
                let id = c.src.id;
                let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) {
                    let l = &mut g.pl[me as usize].library;
                    let at = l.iter().rposition(|&x| x == card).unwrap();
                    l.remove(at);
                    g.shuffle_library(me);
                    g.aura_to = Some(id);
                    g.place = Some(Place::Library);
                    if let (Some(e), true, Some((_, src)), Some(i)) = (&g.def(card).r.equip, answer, g.peril, g.idx(id)) {
                        let was = g.src_of.replace(src);
                        g.aura_color = e.prot_choice.then(|| g.guard_for(i, &e.keeps, true)).flatten();
                        g.src_of = was;
                    }
                    g.enter(card, me, me, 0, false, false, None);
                    (g.aura_to, g.aura_color) = (None, None);
                } else { g.shuffle_library(me) };
                // (a person sees every Aura and may find none; the pilot's choice is among those that help)
                let few = answer.then(|| good.iter().map(|x| all.iter().position(|y| y == x).unwrap()).collect::<Vec<_>>());
                let k = if all.is_empty() { 0 } else { self.ask_by(me, "Attach which Aura from your library?", Some(c.src.card), all.len() + (!answer || self.is_human(me)) as usize, |_, k| or_none(all.get(k).map(|&k| Pick::Card(k))), |g| match &few {
                    Some(few) => few[g.try_strike(me, few.len(), &|g: &mut Game, k: usize| go(g, few[k]))],
                    None => g.try_strike(me, all.len() + 1, &go),
                }) };
                if let Some(&card) = all.get(k) { say!(self, "    finds {}", self.def(card).name) }
                go(self, k);
            }
            Fx::Extort { cost } => {
                if !self.can_pay(me, cost, None, 0) || self.over { return }
                let go = |g: &mut Game, k: usize| if k == 1 {
                    g.pay(me, cost, None, 0);
                    let mut n = 0;
                    for q in g.opps(me) { g.lose_life(q, 1); n += 1 }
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
                let given = self.aura_color.take();
                let k: u8 = match given {
                    Some(k) if !self.asks_color(me, id) => k,
                    _ => 1 << self.ask_by(me, "From which colour?", about, 5 + *colorless as usize, |_, k| Pick::Text(COLOUR_NAMES[k].into()), |g| given.unwrap_or_else(|| best(g)).trailing_zeros() as usize),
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
                let (src, it, that, x, n) = (c.src, c.it, c.that, c.x, c.n);
                if self.idx(src.id).is_none_or(|i| !self.sacrificable(i)) { return }
                let go = |g: &mut Game, k: usize| if let (1, Some(i)) = (k, g.idx(src.id)) {
                    if !g.sacrificed(i) { return }
                    // --- sets (what the event was about is still "it")
                    let mut c = Ctx { it, that, x, n, ..g.ctx(me, src) };
                    g.run(then, &mut c);
                };
                let title = self.titled(me, || format!("Sacrifice {} for: {}?", self.def(src.card).name, self.words(then)));
                let k = self.ask_each(me, &title, Some(src.card), 2, |_, k| no_yes(k), go);
                go(self, k);
            }
            Fx::PayFor { cost, then } => {
                if !self.can_pay(me, cost, None, 0) { return }
                let (src, it, that, x, n) = (c.src, c.it, c.that, c.x, c.n);
                let go = |g: &mut Game, k: usize| if k == 1 {
                    g.pay(me, cost, None, 0);
                    let mut c = Ctx { it, that, x, n, ..g.ctx(me, src) };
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
    pub fn doomed_by(&mut self, how: Option<How>, hurt: i32) { (self.doom, self.hurt) = (how, hurt) }
    pub fn cast_for_free(&mut self, p: u8, card: CardId) { self.cast_free(p, card, p, After::Graveyard, false, false) }
    pub fn castable_from(&self, p: u8, name: &str, z: Place) -> bool { self.may_cast(p, self.db.index[name], Some(z)) }
}
