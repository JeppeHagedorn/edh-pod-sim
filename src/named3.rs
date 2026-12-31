//! Cards by name, the third round: effects of a card or two, limits on blocks and searches, damage that can't be prevented, spells from exiled graveyards, hit counters, a second pile
//! of permanents, spells encoded on creatures, combats after the second main phase. What it remembers is `Third` (`named.third`, src/named.rs); the entries are in
//! data/cards/common.json, the tests in src/tests/named3.rs. A child module of game.rs.
use super::*;
use crate::human::{or_none, yes_no, Pick};
use crate::say;

/// (`Playable::by`) from an opponent's graveyard, for this turn: what is left goes back at the next end step (Mnemonic Betrayal)
const BETRAYED: u32 = u32::MAX - 90;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct Third {
    /// lands from exiled graveyards that nobody may play: card, owner / there is something to give back
    betrayed: Vec<(CardId, u8)>,
    betrayals: bool,
    /// who may play lands from the graveyard this turn
    wills: Vec<u8>,
    /// hit counters on the cards that each player owns in exile
    hits: [i32; 8],
    /// what has attacked which player this turn / which players each player attacked in the last turn they had / who has dealt combat damage to whom this turn
    struck: Vec<(u32, u8)>,
    raids: [u8; 8],
    stings: Vec<(u32, u8)>,
    /// damage to these permanents that will be prevented this turn
    shelters: Vec<(u32, i32)>,
    /// spells that are to be encoded: the creature, the card, its owner, the entry
    pub(super) codes: Vec<(u32, CardId, u8, CardId)>,
    /// tokens that block what this one blocks
    blockers: Vec<(u32, u32)>,
    /// combats still to come after the second main phase
    pub(super) late: u8,
    /// who has played a land this turn, by bit / the turn is over
    pub(super) landed: u8,
    pub(crate) ended: bool,
    /// what the next flicker brings back is bigger / the cards for which that waits until the end step
    pub(super) plus: u8,
    pub(super) grown: Vec<(CardId, u8)>,
    /// the counters with which the copy that is about to enter does
    pub(super) vanish: Option<(&'static str, i32)>,
    /// spells that aren't artifacts, by who cast them this turn
    pub(super) nonart: [i32; 8],
    /// whose next instant or sorcery can't be countered / whose attackers let nobody block with more than one creature this combat, by bit
    pub(super) sure: u8,
    pub(super) tight: u8,
    /// Sagas that were copied by a Saga this turn
    echoes: i32,
    /// how often the trigger is copied
    pub(super) copies: i32,
    /// where the spell that is being cast comes from (None: from hand)
    pub(super) from: Option<Place>,
    /// the counterspell puts what it counters on top of the library
    pub(super) lapsed: bool,
}

/// X of `Action::Cast` from the command zone that means the commander's own ability: put it onto the battlefield (`Rules::from_home`).
pub const SUMMON: i32 = -901;

impl Game {
    /// Is there such an ability that p can pay for? At any time: it isn't a spell.
    pub(super) fn can_summon(&self, p: u8, f: From) -> bool {
        matches!(f, From::Cmd | From::Partner) && self.any.named && !self.split_second() && self.at_home(p).find(|x| x.0 == f).and_then(|x| self.def(x.1).r.from_home.as_ref()).is_some_and(|k| self.can_pay(p, k, None, 0))
    }
    pub(super) fn summon(&mut self, p: u8, f: From) {
        let Some(card) = self.from_card(p, f) else { return };
        let Some(k) = self.def(card).r.from_home else { return };
        self.pay(p, &k, None, 0);
        say!(self, "  puts {} onto the battlefield from the command zone for {}", self.def(card).name, k.mv());
        self.take(p, f);
        // (it isn't cast: no tax for this)
        if f == From::Cmd { self.pl[p as usize].tax -= 2 } else { self.pl[p as usize].partner_tax -= 2 }
        self.place = Some(Place::Command);
        self.enter(card, p, p, 0, false, false, None);
        self.settle();
    }
    // ---- turns
    pub(super) fn named3_turn(&mut self) {
        let old = std::mem::take(&mut self.named.third);
        self.named.third = Third { hits: old.hits, raids: old.raids, grown: old.grown, ..Default::default() };
        let p = self.active;
        for m in &mut self.bf { m.shapes.retain(|s| s.till != Some(p)) }
    }
    /// A turn of p's ends.
    pub(super) fn named3_ends(&mut self, p: u8) {
        self.named.third.raids[p as usize & 7] = self.named.third.struck.iter().fold(0, |k, x| k | 1 << (x.1 & 7));
        self.named.third.shelters.clear();
        self.named.third.wills.clear();
    }
    /// The next end step has begun: what was taken out of graveyards and not cast goes back.
    pub(super) fn betrayal_ends(&mut self) {
        if !std::mem::take(&mut self.named.third.betrayals) { return }
        let mut back: Vec<(CardId, u8)> = std::mem::take(&mut self.named.third.betrayed);
        for q in &mut self.pl { back.extend(q.exile.iter().filter(|e| e.by == BETRAYED).map(|e| (e.card, e.owner))); q.exile.retain(|e| e.by != BETRAYED) }
        for (k, o) in back { self.to_gy(o, k) }
    }
    pub(super) fn may_betray(&self, e: &Playable) -> Option<bool> { (e.by == BETRAYED).then_some(true) }

    // ---- what is looked for
    pub(super) fn third_num(&self, n: &Num, c: &Ctx) -> i32 {
        match n {
            Num::Kept => self.idx(c.src.id).map_or(0, |i| self.bf[i].kept.len() as i32),
            _ => self.idx(c.it.id).map_or(0, |i| { let m = &self.bf[i]; (m.p - m.base[0]).max(0) }),
        }
    }
    pub(super) fn fits_third(&self, k: &More, v: &View, me: u8) -> bool {
        (!k.stung || self.named.third.stings.contains(&(v.id, me)))
            && (!k.singular || !self.bf.iter().any(|m| m.ctrl == v.ctrl && m.id != v.id && self.def(m.card).called() == self.def(v.card).called()))
            && (k.unnamed.is_empty() || self.def(v.card).called() != k.unnamed)
            // (cards of one name aren't told apart)
            && (!k.sunk || self.past.iter().any(|(e, w)| *e == Ev::Buried && w.card == v.card && w.owner == v.owner))
    }
    /// No damage of this source can be prevented (`combat`: it is combat damage).
    pub(super) fn raw_from(&self, src: &View, combat: bool) -> bool {
        self.any.named && self.bf.iter().any(|m| !m.blank && { let r = &self.def(m.card).r; r.raw_all || r.raw_own && combat && m.ctrl == src.ctrl && src.types & CREATURE != 0 })
    }
    /// Damage to the permanent at i, less what is prevented by `Fx::PreventNext`.
    pub(super) fn sheltered_from(&mut self, i: usize, n: i32) -> i32 {
        let id = self.bf[i].id;
        let mut n = n;
        for s in self.named.third.shelters.iter_mut().filter(|s| s.0 == id) { let k = s.1.min(n); s.1 -= k; n -= k }
        n
    }
    /// An attack against this one's controller from the last turn of theirs lets it attack q.
    pub(super) fn grudges(&self, m: &Perm, q: Option<u8>) -> bool {
        !m.blank && self.def(m.card).r.grudge && (0..self.pl.len() as u8).any(|o| q.is_none_or(|q| q == o) && o != m.ctrl && self.named.third.raids[o as usize & 7] >> m.ctrl & 1 == 1)
    }
    /// The attackers are declared.
    pub(super) fn third_attack(&mut self, id: u32, q: u8) {
        self.named.third.struck.push((id, q));
        if self.idx(id).is_some_and(|i| !self.bf[i].blank && self.def(self.bf[i].card).r.one_block) { self.named.third.tight |= 1 << (self.active & 7) }
    }
    pub(super) fn third_hit(&mut self, src: &View, q: u8) { if !self.named.third.stings.contains(&(src.id, q)) { self.named.third.stings.push((src.id, q)) } }
    /// Somebody attacks whose creature lets nobody block with more than one creature: of these blocks only the best one stands.
    pub(super) fn one_block_each(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        if self.named.third.tight == 0 || q == self.active { return }
        let worth = |b: &(u32, u8, Vec<u32>)| self.idx(b.0).map_or(0, |i| self.bf[i].p);
        // (menace: it can't be blocked at all)
        for b in blocks.iter_mut().filter(|b| b.1 == q) { if self.idx(b.0).is_some_and(|i| self.bf[i].kw & (MENACE | THREE_BLOCKERS) != 0) { b.2.clear() } b.2.truncate(1) }
        let best = blocks.iter().enumerate().filter(|(_, b)| b.1 == q && !b.2.is_empty()).max_by_key(|(_, b)| worth(b)).map(|x| x.0);
        for (k, b) in blocks.iter_mut().enumerate() { if b.1 == q && Some(k) != best { b.2.clear() } }
    }
    /// The tokens that enter blocking.
    pub(super) fn new_blockers(&mut self, blocks: &mut [(u32, u8, Vec<u32>)]) {
        for (token, by) in std::mem::take(&mut self.named.third.blockers) {
            let Some(i) = self.idx(token) else { continue };
            if let Some(b) = blocks.iter_mut().find(|b| b.2.contains(&by)) { b.2.push(token); self.bf[i].blocking = true }
        }
    }
    /// Another combat and main phase after the second main phase.
    pub(crate) fn late_combat(&mut self) -> bool {
        if self.named.third.late == 0 { return false }
        self.named.third.late -= 1;
        for m in &mut self.bf { if m.attacked && m.types & CREATURE != 0 { m.wake() } }
        self.more.extend([Phase::Combat, Phase::Main2]);
        true
    }
    /// The nonbasic lands of p that stay tapped, as only one of them untaps.
    pub(super) fn wintry(&mut self, p: u8, held: &[u32]) -> Vec<u32> {
        if !self.any.named || !self.bf.iter().any(|m| !m.blank && self.def(m.card).r.winter) { return vec![] }
        let mut of: Vec<(i32, u32)> = self.bf.iter().filter(|m| m.ctrl == p && m.tapped && !held.contains(&m.id) && m.types & LAND != 0 && self.def(m.card).types & BASIC == 0).map(|m| { let r = &self.def(m.card).r; (-r.mana.iter().map(|a| 10 * a.n + a.c.len() as i32).max().unwrap_or(0), m.id) }).collect();
        of.sort();
        if of.len() > 1 && self.is_human(p) {
            let ids: Vec<u32> = of.iter().map(|x| x.1).collect();
            let k = self.ask_by(p, "Untap which nonbasic land?", None, ids.len(), |_, k| Pick::Perm(ids[k]), |_| 0);
            let one = of.remove(k);
            of.insert(0, one);
        }
        of.into_iter().skip(1).map(|x| x.1).collect()
    }
    /// A permanent enters: what it is besides because of others (Master Biomancer).
    pub(super) fn enters_as_well(&mut self, i: usize) {
        let (p, id) = (self.bf[i].ctrl, self.bf[i].id);
        let of: Vec<&'static String> = self.bf.iter().filter(|m| m.ctrl == p && m.id != id && !m.blank).filter_map(|m| self.def(m.card).r.enter_sub.as_ref().filter(|(f, _)| self.fits_at(f, i, p, m.id)).map(|x| &x.1)).collect();
        for s in of { let subs = self.db.sub_bit(s); self.bf[i].shapes.push(blocks::Shape { subs, lasting: true, ..Default::default() }) }
    }
    /// The card that lets p cast from the graveyard gives the spell an ability.
    pub(super) fn let_with(&mut self, by: u32, id: u32) {
        let Some(name) = self.idx(by).and_then(|i| self.def(self.bf[i].card).r.lets_with.as_ref()) else { return };
        let k = self.db.index[name];
        if let Some(i) = self.idx(id) { self.bf[i].given.get_or_insert_default().push((k, true)) }
    }
    /// The spell has resolved: the card of one that was encoded goes from the graveyard into exile.
    pub(super) fn encoded(&mut self) {
        for (id, card, q, name) in std::mem::take(&mut self.named.third.codes) {
            let Some(k) = self.pl[q as usize].gy.iter().rposition(|&x| x == card) else { continue };
            self.pl[q as usize].gy.remove(k);
            self.pl[q as usize].gone.push(card);
            if let Some(i) = self.idx(id) { self.bf[i].given.get_or_insert_default().push((name, true)); say!(self, "    {} is encoded on {}", self.def(card).name, self.def(self.bf[i].card).name) }
        }
    }
    /// p has proliferated.
    pub(super) fn bloomed(&mut self, p: u8) { if self.any.named { let v = self.plain_view(self.deck(p).commander, p); self.emit(Ev::Bloomed, v, p) } }

    /// The last part of `refresh` for these rules.
    pub(super) fn refresh_named3(&mut self) {
        for k in 0..self.bf.len() {
            let n = if self.bf[k].blank { 0 } else { self.def(self.bf[k].card).r.leads_tokens };
            if n == 0 { continue }
            let p = self.bf[k].ctrl;
            let of: Vec<u8> = self.bf.iter().filter(|m| m.owner == p && m.types & CREATURE != 0 && self.is_commander(m)).map(|m| m.ctrl).collect();
            for q in of { for i in 0..self.bf.len() { if self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0 && self.view(i).token { self.bf[i].p += n; self.bf[i].t += n } } }
        }
        for k in 0..self.bf.len() {
            if self.bf[k].blank || !self.def(self.bf[k].card).r.exposes { continue }
            let p = self.bf[k].ctrl;
            for m in self.bf.iter_mut().filter(|m| m.ctrl != p && m.types & CREATURE != 0) { m.kw &= !(HEXPROOF | HEXPROOF_MONO | HEXPROOF_ABILITIES) }
        }
    }
    /// Ward of the permanent at i doesn't trigger (Nowhere to Run).
    pub(crate) fn unwarded(&self, i: usize) -> bool {
        self.any.named && self.bf[i].types & CREATURE != 0 && self.bf.iter().any(|m| m.ctrl != self.bf[i].ctrl && !m.blank && self.def(m.card).r.exposes)
    }
    /// Something lets p cast this card as though it had flash, for now.
    pub(crate) fn flashes_by(&self, p: u8, card: CardId) -> bool {
        self.any.named && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.give_flash_if.as_ref().is_some_and(|(f, k)| self.fits(f, &self.card_view(card, p), p, 0) && self.cond(k, &self.ctx(p, self.view(self.idx(m.id).unwrap())))))
    }
    /// What makes ninjutsu abilities cheaper (Silver-Fur Master).
    pub(super) fn less_ninja(&self, p: u8, k: Cost) -> Cost {
        if !self.any.named { return k }
        let less: i32 = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.less_ninja).sum();
        Cost { g: (k.g as i32 - less).max(0) as u8, ..k }
    }
    /// What p controls can't make p search a library (Ashiok).
    pub(super) fn cant_search(&self, p: u8) -> bool { self.any.named && self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.no_search) }
    /// The first instant or sorcery each turn costs less for flooded lands (Eluge).
    pub(super) fn less_flood(&self, p: u8, card: CardId, cost: &mut Cost) {
        if self.def(card).types & (INSTANT | SORCERY) == 0 || self.pl[p as usize].spells > 0 || !self.has(p, |r| r.floods) { return }
        let kind = Counted::of("flood");
        let mut n = self.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0 && self.kind_on(m, kind) > 0).count() as u8;
        let k = n.min(cost.c[1]);
        cost.c[1] -= k;
        n -= k;
        cost.g -= n.min(cost.g);
    }
    /// A noncreature spell that costs more than p has lands, against a Lavinia.
    pub(super) fn capped(&self, p: u8, card: CardId, x: i32) -> bool {
        let v = self.spell_view(card, p, x, false);
        v.types & CREATURE == 0 && v.mv > self.lands(p) && self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.land_cap)
    }
    pub(super) fn drawn_twice(&self, p: u8, n: i32) -> i32 {
        let k = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter(|m| self.def(m.card).r.draw_two_if.as_ref().is_some_and(|k| self.cond(k, &self.ctx(p, self.view(self.idx(m.id).unwrap()))))).count().min(5);
        n << k
    }
    pub(super) fn lands_out(&self, p: u8) -> bool { self.named.third.wills.contains(&p) || self.pl[p as usize].emblems.iter().any(|&k| self.def(k).r.permits.iter().any(|r| r.lands)) }

    // ---- for tests
    #[cfg(test)]
    pub fn tight_after(&mut self, id: u32, q: u8) { self.third_attack(id, q); let i = self.idx(id).unwrap(); self.leave(i, How::Exile) }
    #[cfg(test)]
    pub fn one_block_for(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) { self.one_block_each(q, blocks) }
    #[cfg(test)]
    pub fn lose_life_now(&mut self, q: u8, n: i32) { self.lose_life(q, n) }

    /// The same as `flicker`, and what comes back may be bigger.
    pub(super) fn flick(&mut self, ids: &[u32], by: u8, under_you: bool, later: bool, plus: u8) { self.named.third.plus = plus; self.flicker(ids, by, under_you, later) }
    /// It enters with one counter more.
    pub(super) fn plussed(&mut self, id: u32, plus: u8) {
        let Some(i) = self.idx(id) else { return };
        if plus & 1 != 0 && self.bf[i].types & CREATURE != 0 { self.bf[i].counters += if self.any.grows { self.grown(i, 1) } else { 1 } }
        if plus & 2 != 0 && self.bf[i].types & PLANESWALKER != 0 && !is_battle(self.bf[i].types) { let p = self.bf[i].ctrl; self.put_kind(i, crate::db::Counted::of("loyalty"), 1, p); }
        self.refresh();
    }
    /// The counterspell said so: the card goes on top of its owner's library.
    pub(super) fn lapse(&mut self, owner: u8, card: CardId) { self.pl[owner as usize].library.push(card); self.pl[owner as usize].known_top = true }
    /// A Saga makes a copy of an enchantment with lore counters on it: as many a turn as win any fight, a few in a trial.
    pub(super) fn saga_echo(&mut self) -> bool { self.named.third.echoes += 1; self.named.third.echoes > if self.depth > 0 { 3 } else { 20 } }
    /// So many combats this turn that the pilot pays for no more.
    pub(crate) fn fought_enough(&self) -> bool { self.arms.combats >= if self.depth > 0 { 3 } else { 24 } }
    /// Ethersworn Canonist: p has cast a spell that is no artifact.
    pub(super) fn one_more_no(&self, p: u8, card: CardId) -> bool {
        self.named.third.nonart[p as usize & 7] > 0 && self.def(card).types & ARTIFACT == 0 && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.one_nonartifact)
    }
    /// The abilities of a permanent were countered by this creature: it has none as long as that one stays.
    pub(super) fn tied_down(&mut self, by: CardId, q: u8, it: u32) {
        let Some(id) = self.bf.iter().rev().find(|m| m.card == by && m.ctrl == q).map(|m| m.id) else { return };
        let Some(i) = self.idx(it).filter(|&i| self.bf[i].types & (ARTIFACT | CREATURE | PLANESWALKER) != 0 && !is_battle(self.bf[i].types)) else { return };
        say!(self, "    {} loses all abilities", self.def(self.bf[i].card).name);
        self.bf[i].shapes.push(blocks::Shape { stripped: true, lasting: true, tie: Some(id), ..Default::default() });
        self.refresh();
    }
    /// Another upkeep after the first one for whoever is enchanted so.
    pub(super) fn more_upkeeps(&mut self, p: u8) {
        for _ in 0..self.bf.iter().filter(|m| m.mark == Some(p) && !m.blank && self.def(m.card).r.haze).count() {
            if self.over || !self.pl[p as usize].alive { return }
            say!(self, "  another upkeep");
            self.before_draws(p, Ev::Upkeep);
            let v = self.plain_view(self.deck(p).commander, p);
            self.emit(Ev::Upkeep, v, p);
            self.emit(Ev::AnyUpkeep, v, p);
            self.settle();
            // --- names4 (the initiative)
            if self.named.four.initiative == Some(p) { self.initiative_upkeep(p) }
            self.upkeep_costs(p);
            self.tick_suspended();
        }
    }
    /// The colours of mana that Gates of p's could make.
    pub(super) fn gate_colors(&self, p: u8) -> u8 {
        let gate = self.db.sub_bit("Gate");
        let mut k = 0;
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.ctrl != p || m.subs & gate == 0 { continue }
            for (s, c) in [(self.db.plains, 1), (self.db.island, 2), (self.db.swamp, 4), (self.db.mountain, 8), (self.db.forest, 16)] { if m.subs & s != 0 { k |= c } }
            if m.blank { continue }
            for a in &self.def(m.card).r.mana {
                k |= match a.c.as_str() { "any" => self.deck(p).colors, "gates" => 0, "lands" => self.land_types(p, true), "opp" => self.opp_colors(p), c => mask_of(c) | if c.contains('H') { m.chosen } else { 0 } };
            }
        }
        k & 31
    }
    /// Each of n parts of this cost is two mana or one of a colour: as many of these as can be paid.
    pub(super) fn two_or_one(&self, p: u8, c: char, n: u8, cost: Cost, v: &View) -> Cost {
        let Some(i) = crate::db::COLORS.iter().position(|&x| x == c) else { return cost };
        let way = |k: u8| { let mut w = cost; w.g = w.g.saturating_sub(2 * k); w.c[i] += k; w };
        (1..=n.min(cost.g.div_ceil(2))).rev().map(way).find(|w| self.can_pay(p, w, Some(v), 0)).unwrap_or(cost)
    }
    /// The ability k of a permanent copies an ability X times: how often p pays for (0: not at all).
    pub(super) fn copies_paid(&mut self, p: u8, id: u32, k: u8) -> i32 {
        let Some(i) = self.idx(id) else { return 0 };
        if self.def(self.bf[i].card).r.act[k as usize].cost.x == 0 { return self.legal(p, Action::Ability(id, k, 0)) as i32 }
        let most = (1..=if self.is_human(p) { 20 } else { 3 }).take_while(|&x| self.legal(p, Action::Ability(id, k, x))).last().unwrap_or(0);
        if most < 2 || !self.is_human(p) { return most }
        let of: Vec<i32> = (1..=most).collect();
        1 + self.choose_number(p, "Copy it how many times?", Some(self.bf[i].card), &of, |_| of.len() - 1) as i32
    }
    /// Who controls it as it enters: an opponent that its player chooses.
    pub(super) fn sent_to(&mut self, card: CardId, p: u8) -> u8 {
        let of = self.opps(p);
        let weak = |g: &Game| { let w = g.weights(p); of.iter().copied().max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize])) };
        self.choose_player(p, &format!("Who controls {}?", self.def(card).name), Some(card), &of, weak).unwrap_or(p)
    }
    /// What gives this player's permanents mana abilities beside those on the battlefield: rules for a turn, and what a copy has besides.
    pub(super) fn lenders(&self, p: u8) -> Vec<(u32, &'static (Filter, ManaAb))> {
        if !self.any.named { return vec![] }
        let mut v: Vec<(u32, &'static (Filter, ManaAb))> = self.pl[p as usize].rules.iter().filter_map(|r| self.def(r.card).r.lend_mana.as_ref().map(|l| (0, l))).collect();
        v.extend(self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.also?).r.lend_mana.as_ref().map(|l| (m.id, l))));
        v
    }

    // ---- effects
    pub(super) fn apply_named3(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::Riposte { n, f } => {
                let n = self.num(n, c);
                if n <= 0 { return }
                let v = self.idx(c.it.id).map_or(c.it, |i| self.view(i));
                let mut of: Vec<(f32, u32)> = self.open_players(me, true).into_iter().map(|q| (if q == me { -99.0 } else if self.pl[q as usize].life <= n { 60.0 } else { n as f32 * self.weights(me)[q as usize] + 0.5 }, PLAYER | q as u32)).collect();
                for i in 0..self.bf.len() {
                    let m = &self.bf[i];
                    if m.types & (CREATURE | PLANESWALKER) == 0 || !self.targetable(i, me) || !self.fits_at(f, i, me, c.src.id) || m.tprot & v.colors != 0 { continue }
                    let kills = if m.types & CREATURE != 0 { m.kw & INDESTRUCTIBLE == 0 && m.dmg + n >= m.t } else { m.charge <= n };
                    // (what sends damage back never ends it)
                    let back = !m.blank && self.def(m.card).r.damage.iter().any(|h| !h.fx.is_empty());
                    of.push((if self.side(i) == me || back { -50.0 } else if kills { self.perm_value(i) } else { 0.0 }, m.id));
                }
                of.sort_by(|a, b| b.0.total_cmp(&a.0));
                if !self.is_human(me) { of.retain(|x| x.0 > -50.0); of.truncate(4) }
                if of.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| {
                    let t = of[k].1;
                    if t & PLAYER != 0 { g.dmg_player((t & 7) as u8, n, &v, false) } else if let Some(i) = g.idx(t).and_then(|i| g.targeted(i, me)) { g.dmg_perm(i, n, &v) }
                };
                let title = format!("{} deals {n} damage to which target?", self.def(v.card).name);
                let k = if self.depth > 0 { 0 } else { self.ask_each(me, &title, about, of.len(), |_, k| if of[k].1 & PLAYER != 0 { Pick::Player((of[k].1 & 7) as u8) } else { Pick::Perm(of[k].1) }, go) };
                say!(self, "    {} deals {n} damage to {}", self.def(v.card).name, if of[k].1 & PLAYER != 0 { self.name((of[k].1 & 7) as u8) } else { self.idx(of[k].1).map_or(String::new(), |i| self.def(self.bf[i].card).name.clone()) });
                go(self, k);
            }
            Fx::TargetOther { fx } => {
                let of: Vec<u8> = self.open_players(me, true).into_iter().filter(|&q| q != c.that).collect();
                if of.is_empty() { return }
                let w = self.weights(me);
                let good = |g: &Game| of.iter().copied().filter(|&q| q != me).max_by(|&a, &b| { let v = |q: u8| w[q as usize] / g.pl[q as usize].life.max(1) as f32; v(a).total_cmp(&v(b)) }).or(of.first().copied());
                let Some(q) = self.choose_player(me, "Which other player?", about, &of, good) else { return };
                if q != me { self.crime(me) }
                let was = std::mem::replace(&mut c.that, q);
                self.run(fx, c);
                c.that = was;
            }
            Fx::Pry => {
                let q = c.that;
                let Some(card) = self.pop_top(q) else { return };
                say!(self, "    {} exiles {}", self.name(q), self.def(card).name);
                let mut of = vec![(card, q)];
                if self.def(card).types & LAND == 0 { self.cast_one(me, &mut of, 999, After::Graveyard); }
                for (k, o) in of { self.pl[o as usize].gone.push(k) }
            }
            Fx::Betrayal => {
                self.named.third.betrayals = true;
                let mut n = 0;
                for q in self.opps(me) {
                    for card in std::mem::take(&mut self.pl[q as usize].gy) {
                        n += 1;
                        if self.def(card).types & LAND != 0 && self.def(card).back.is_none() { self.named.third.betrayed.push((card, q)); continue }
                        let until = self.turn;
                        self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: q, any: true, by: BETRAYED });
                    }
                }
                say!(self, "    {n} cards are exiled from the graveyards of the others");
            }
            Fx::Will => { say!(self, "    {} may play lands from the graveyard this turn", self.name(me)); self.named.third.wills.push(me) }
            Fx::HitMark => {
                let (card, q) = (c.it.real, c.it.owner as usize);
                let Some(k) = self.pl[q].gy.iter().rposition(|&x| x == card) else { return };
                self.pl[q].gy.remove(k);
                self.pl[q].gone.push(card);
                self.named.third.hits[q & 7] += 1;
                say!(self, "    {} is exiled with a hit counter", self.def(card).name);
            }
            Fx::Collect { fx } => {
                let q = c.that as usize & 7;
                if self.named.third.hits[q] <= 0 || !self.choose_may(me, "Remove a hit counter?", about, |_| true) { return }
                self.named.third.hits[q] -= 1;
                self.run(fx, c);
            }
            Fx::AirbendMany { f } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(f, i, me, c.src.id) && g.targetable(i, me)).map(|i| g.bf[i].id).collect::<Vec<_>>();
                // (what is about to go anyway, or enters again with a gain that is worth {2}; no tokens)
                let mana = self.mana_available(me);
                let hint = |g: &Game| {
                    let mut v: Vec<(f32, u32)> = of(g).into_iter().filter_map(|id| { let i = g.idx(id)?; let m = &g.bf[i]; if g.view(i).token { return None } let gain = if g.dying.contains(&id) || g.doomed.contains(&id) { 9.0 } else if g.def(m.card).r.trig.iter().any(|t| t.on == Ev::EnterSelf) && m.counters <= 0 { 0.5 + 0.2 * g.def(m.card).mv as f32 } else { return None }; Some((gain, id)) }).collect();
                    v.sort_by(|a, b| b.0.total_cmp(&a.0));
                    let mut left = mana / 2;
                    v.into_iter().filter(|x| x.0 > 5.0 || { left -= 1; left >= 0 }).map(|x| x.1).collect()
                };
                let n = of(self).len();
                for id in self.choose_perms(me, "Airbend which #?", about, of, 0, n, hint) { if let Some(i) = self.idx(id).and_then(|i| self.targeted(i, me)) { self.airbent(i) } }
            }
            Fx::Levitate { f } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(f, i, me, 0) && g.targetable(i, me)).collect::<Vec<_>>();
                let w = self.weights(me);
                let worth = |g: &Game, i: usize| g.perm_value(i) * w[g.side(i) as usize];
                let Some(i) = self.choose_perm(me, "Exile which #? (its owner may cast it)", about, true, of, |g| of(g).into_iter().filter(|&i| g.side(i) != me && worth(g, i) > 0.0).max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                let (id, card, q, token) = (self.bf[i].id, self.bf[i].real(), self.bf[i].owner, self.view(i).token);
                say!(self, "    exiles {}, its owner may cast it", self.def(self.bf[i].card).name);
                self.leave(i, How::Exile);
                if token || self.idx(id).is_some() { return }
                let l = &mut self.pl[q as usize].gone;
                let Some(k) = l.iter().rposition(|&x| x == card) else { return };
                l.remove(k);
                self.pl[q as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q, any: false, by: 0 });
            }
            Fx::CopyBrief => {
                let (card, x) = (c.it.card, c.n);
                if self.def(card).types & PERMANENT == 0 { return self.copy_spell(me, card, x) }
                if self.bf.iter().filter(|m| m.ctrl == me).count() >= 150 { return }
                say!(self, "    {} copies {}: a token for this turn", self.name(me), self.def(card).name);
                self.token_copy = Some(Some(How::Sacrifice));
                self.enter(card, me, me, x, false, true, None);
            }
            Fx::Shatter { f, sum } => {
                let sum = self.num(sum, c).max(0);
                let all: Vec<(u32, i32, f32)> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, c.src.id) && self.targetable(i, me)).map(|i| (self.bf[i].id, self.view(i).mv, if self.side(i) == me { -1.0 } else { self.perm_value(i) + 0.01 })).filter(|x| x.1 <= sum).collect();
                let mut of: Vec<u32> = vec![];
                if self.is_human(me) {
                    loop {
                        let left = sum - all.iter().filter(|x| of.contains(&x.0)).map(|x| x.1).sum::<i32>();
                        let rest: Vec<u32> = all.iter().filter(|x| !of.contains(&x.0) && x.1 <= left).map(|x| x.0).collect();
                        if rest.is_empty() || self.over { break }
                        let title = format!("Destroy which #? (mana value {left} left)");
                        let k = self.ask_by(me, &title, about, rest.len() + 1, |_, k| or_none(rest.get(k).map(|&x| Pick::Perm(x))), |_| (0..rest.len()).filter(|&k| all.iter().any(|x| x.0 == rest[k] && x.2 > 0.0)).max_by(|&a, &b| { let v = |k: usize| all.iter().find(|x| x.0 == rest[k]).unwrap().2; v(a).total_cmp(&v(b)) }).unwrap_or(rest.len()));
                        let Some(&x) = rest.get(k) else { break };
                        of.push(x);
                    }
                } else {
                    let cap = sum.min(60) as usize;
                    let mut best: Vec<(f32, Vec<u32>)> = vec![(0.0, vec![]); cap + 1];
                    for &(id, mv, v) in all.iter().filter(|x| x.2 > 0.0) {
                        let mv = mv.max(0) as usize;
                        for s in (mv..=cap).rev() { let x = best[s - mv].0 + v; if x > best[s].0 { let mut l = best[s - mv].1.clone(); l.push(id); best[s] = (x, l) } }
                    }
                    of = best.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map_or(vec![], |x| x.1);
                }
                let of: Vec<u32> = of.into_iter().filter(|&id| self.idx(id).and_then(|i| self.targeted(i, me)).is_some()).collect();
                for &id in &of { if let Some(i) = self.idx(id) { say!(self, "    destroys {}", self.def(self.bf[i].card).name) } }
                self.leave_together(&of, How::Destroy);
            }
            Fx::PickHand => {
                let q = c.that;
                // (in a trial nobody knows what is there)
                if q == me || self.depth > 0 { return }
                let had = self.pl[q as usize].hand.clone();
                say!(self, "    {} looks at the hand of {}", self.name(me), self.name(q));
                let mut of: Vec<(CardId, u8)> = had.iter().filter(|&&k| self.def(k).types & LAND == 0).map(|&k| (k, q)).collect();
                // (it leaves the hand as it is cast)
                let mut seen = of.clone();
                seen.dedup();
                let all: Vec<usize> = (0..of.len()).filter(|&k| self.castable_free(me, of[k].0)).collect();
                if all.is_empty() { return }
                let mut all = all;
                all.sort_by_key(|&k| -self.def(of[k].0).mv);
                if !self.is_human(me) { all.truncate(6) }
                let go = |g: &mut Game, k: usize| if let Some(&k) = all.get(k) {
                    let card = of[k].0;
                    if let Some(h) = g.pl[q as usize].hand.iter().position(|&x| x == card) { g.pl[q as usize].hand.remove(h); }
                    g.cast_free(me, card, q, After::Graveyard, false, false)
                };
                let k = self.ask_each(me, "Cast which card without paying its mana cost?", about, all.len() + 1, |_, k| or_none(all.get(k).map(|&k| Pick::Card(of[k].0))), go);
                go(self, k);
                of.clear();
            }
            Fx::Sunder => {
                let q = c.that;
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q).map(|i| (self.perm_value(i) + 0.1, self.bf[i].id)).collect();
                if all.is_empty() { return }
                all.sort_by(|a, b| b.0.total_cmp(&a.0));
                // two piles as alike as can be: whatever they keep, half is gone
                let split = |_: &Game| { let (mut a, mut b, mut one) = (0.0, 0.0, vec![]); for &(v, id) in &all { if a <= b { a += v; one.push(id) } else { b += v } } one };
                let ids: Vec<u32> = all.iter().map(|x| x.1).collect();
                let title = format!("The first pile of {}'s permanents (the others are the second one)", self.name(q));
                let one = self.choose_perms(me, &title, about, |_| ids.clone(), 0, ids.len(), split);
                let two: Vec<u32> = ids.iter().copied().filter(|x| !one.contains(x)).collect();
                let v = |l: &[u32]| all.iter().filter(|x| l.contains(&x.1)).map(|x| x.0).sum::<f32>();
                let words = |g: &Game, l: &[u32]| if l.is_empty() { "Sacrifice nothing (an empty pile)".into() } else { format!("Sacrifice {}", l.iter().filter_map(|&x| g.idx(x)).map(|i| g.def(g.bf[i].card).name.as_str()).collect::<Vec<_>>().join(", ")) };
                let k = self.ask_by(q, "Which pile do you sacrifice?", about, 2, |g, k| Pick::Text(words(g, if k == 0 { &one } else { &two })), |_| (v(&two) < v(&one)) as usize);
                let of: Vec<u32> = if k == 0 { one } else { two }.into_iter().filter(|&x| self.idx(x).is_some_and(|i| self.sacrificable(i))).collect();
                say!(self, "    {} sacrifices {} permanents", self.name(q), of.len());
                self.leave_together(&of, How::Sacrifice);
            }
            Fx::Bestow => {
                let mut left: Vec<u8> = (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect();
                let w = self.weights(me);
                // (for its own player what is worth most: a card with few in hand, else counters with a good creature, else Treasures; then who is least of a threat)
                let mine = if self.pl[me as usize].hand.len() <= 2 { 1 } else if self.bf.iter().any(|m| m.ctrl == me && m.types & CREATURE != 0 && m.kw & (FLYING | UNBLOCKABLE) != 0 && !m.sick) { 0 } else { 2 };
                for k in 0..3 {
                    if left.is_empty() || self.over { return }
                    let title = ["Who puts two +1/+1 counters on a creature?", "Who draws a card?", "Who creates two Treasure tokens?"][k];
                    let hint = |_: &Game| if k == mine && left.contains(&me) { Some(me) } else { left.iter().copied().filter(|&q| q != me).min_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize])).or(left.first().copied()) };
                    let Some(q) = self.choose_player(me, title, about, &left, hint) else { return };
                    left.retain(|&x| x != q);
                    match k {
                        0 => {
                            let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                            if let Some(i) = self.choose_perm(q, "Two +1/+1 counters on which creature?", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))) { say!(self, "    {} puts two counters on {}", self.name(q), self.def(self.bf[i].card).name); self.add_counters(i, 2) }
                        }
                        1 => { say!(self, "    {} draws a card", self.name(q)); self.draw(q, 1) }
                        _ => { say!(self, "    {} creates two Treasures", self.name(q)); let t = self.db.treasure; for _ in 0..2 { self.enter(t, q, q, 0, false, false, None); } }
                    }
                }
            }
            Fx::EachPicks { of } => {
                let was = c.that;
                let mut picks = vec![];
                for q in self.opps(me) {
                    // (each looks only at what comes of its own choice)
                    let base = Ctx { that: q, used: vec![], ..Game::again(c) };
                    let go = |g: &mut Game, k: usize| { let mut c = Game::again(&base); g.run(&of[k], &mut c) };
                    let k = if self.depth > 1 { 0 } else { self.ask_each(q, "Choose one", about, of.len(), |g, k| Pick::Text(g.words_on(&of[k], &base.src, &base.it)), go) };
                    picks.push((q, k));
                }
                for (q, k) in picks { if self.over { return } say!(self, "    {} has chosen", self.name(q)); c.that = q; self.run(&of[k], c) }
                c.that = was;
            }
            Fx::Compare => {
                let q = c.that;
                let (a, b) = (self.pop_top(me), self.pop_top(q));
                let mv = |g: &Game, k: Option<CardId>| k.map_or(0, |k| g.def(k).mv);
                for (p, k) in [(me, a), (q, b)] { if let Some(k) = k { say!(self, "    {} reveals {}", self.name(p), self.def(k).name) } }
                let (x, y) = (mv(self, a), mv(self, b));
                for (p, k) in [(me, a), (q, b)] { if let Some(k) = k { self.pl[p as usize].hand.push(k) } }
                if y > 0 { self.lose_life(me, y) }
                if x > 0 { self.lose_life(q, x) }
            }
            Fx::Destiny => {
                static LOSE: Fx = Fx::LoseGame;
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&q| self.named.third.struck.contains(&(c.src.id, q))).collect();
                for q in of { let mut k = Ctx { ctrl: q, used: vec![], ..Game::again(c) }; self.apply(&LOSE, &mut k) }
            }
            Fx::ExchangeLife => {
                let Some(i) = self.idx(c.src.id) else { return };
                let (t, l) = (self.bf[i].t, self.pl[me as usize].life);
                if self.pl[me as usize].fixed.is_some() || self.pl[me as usize].aegis.is_some() || self.named.no_loss && t < l || t > l && (self.any.burn && self.no_gain(me) || self.never_heals(me)) { return }
                say!(self, "    {} has {t} life now, the toughness of {} is {l}", self.name(me), self.def(self.bf[i].card).name);
                if t < l { self.lose_life(me, l - t) } else { self.gain(me, t - l) }
                if let Some(i) = self.idx(c.src.id) { let p = self.bf[i].base[0]; self.bf[i].shapes.push(blocks::Shape { pt: Some([p, l]), lasting: true, ..Default::default() }) }
            }
            Fx::PreventNext { n, f } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(f, i, me, c.src.id) && g.targetable(i, me)).collect::<Vec<_>>();
                let hint = |g: &Game| of(g).into_iter().filter(|&i| g.side(i) == me).max_by(|&a, &b| { let v = |i: usize| g.perm_value(i) + if g.dying.contains(&g.bf[i].id) || g.doomed.contains(&g.bf[i].id) { 50.0 } else { 0.0 }; v(a).total_cmp(&v(b)) });
                let Some(i) = self.choose_perm(me, "Prevent damage to which #?", about, false, of, hint) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    the next {n} damage to {} this turn is prevented", self.def(self.bf[i].card).name);
                self.named.third.shelters.push((self.bf[i].id, *n));
            }
            Fx::Smog { n } => {
                let of = self.open_players(me, true);
                let w = self.weights(me);
                // (whoever has the most to lose; nobody with cards left: it does nothing)
                let Some(q) = self.choose_player(me, &format!("Who discards {n} cards?"), about, &of, |g| of.iter().copied().filter(|&q| q != me).max_by(|&a, &b| { let v = |q: u8| g.pl[q as usize].hand.len().min(2) as f32 * (1.0 + w[q as usize]); v(a).total_cmp(&v(b)) })) else { return };
                if q != me { self.crime(me) }
                say!(self, "    {} discards {n} cards", self.name(q));
                self.discard(q, *n as usize);
                if self.over || !self.pl[q as usize].alive { return }
                let worth = |g: &Game| g.opps(q).into_iter().any(|o| !g.pl[o as usize].hand.is_empty() && !g.veiled(o));
                let card = c.src.card;
                if self.choose_may(q, &format!("Copy {}?", self.def(card).name), about, worth) { self.copy_spell(q, card, 0) }
            }
            Fx::Encode { name } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                // (one that gets through)
                let worth = |g: &Game, i: usize| { let m = &g.bf[i]; (if m.kw & UNBLOCKABLE != 0 { 9.0 } else if m.kw & (FLYING | SHADOW) != 0 { 5.0 } else if m.kw & MENACE != 0 { 2.0 } else { 0.0 }) + 0.1 * g.perm_value(i) - if m.p <= 0 { 20.0 } else { 0.0 } };
                let Some(i) = self.choose_perm(me, "Encode it on which creature?", about, true, of, |g| of(g).into_iter().max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))) else { return };
                let k = self.db.index[name];
                self.named.third.codes.push((self.bf[i].id, c.src.card, me, k));
            }
            Fx::Decode { card } => {
                let k = self.db.index[card];
                let there = self.pl.iter().any(|q| q.gone.contains(&k)) || self.depth > 0;
                if !there || self.over || !self.castable_free(me, k) { return }
                let go = |g: &mut Game| g.cast_free(me, k, me, After::Nowhere, false, false);
                if self.ask_each(me, &format!("Cast a copy of {card}?"), Some(k), 2, |_, k| yes_no(k), |g, k| if k == 0 { go(g) }) == 0 { go(self) }
                // (a copy is no card: it isn't encoded anew)
                self.named.third.codes.retain(|x| x.1 != k);
            }
            Fx::FireBy { n } => {
                let n = self.num(n, c);
                if n <= 0 { return }
                say!(self, "    adds {n} red mana");
                self.pl[me as usize].pool[3] += n;
                self.bent_by(me, staples::FIRE_BENT);
            }
            Fx::Reflect { f, name } => {
                let id = c.src.id;
                if self.idx(id).is_none() { return }
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, id) && self.targetable(i, me)).map(|i| (-self.perm_value(i), self.bf[i].id)).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                if !self.is_human(me) { all.truncate(6) }
                let also = self.db.index[name];
                let go = |g: &mut Game, k: usize| {
                    if let Some(j) = all.get(k).and_then(|x| g.idx(x.1)) {
                        let (card, common, imprint) = (g.bf[j].card, g.bf[j].common, g.bf[j].imprint.filter(|_| g.def(g.bf[j].card).token));
                        let shapes: Vec<blocks::Shape> = g.bf[j].shapes.iter().filter(|s| s.copied).cloned().collect();
                        g.becomes(id, card, common, imprint, false);
                        if let Some(i) = g.idx(id) { let m = &mut g.bf[i]; m.shapes.retain(|s| !s.copied); m.shapes.extend(shapes); m.also = Some(also) }
                    }
                    if let Some(i) = g.idx(id) { g.add_counters(i, 1) }
                    g.refresh();
                };
                let k = if self.depth > 1 { 0 } else { self.ask_each(me, "Become a copy of which #?", about, all.len() + 1, |_, k| or_none(all.get(k).map(|x| Pick::Perm(x.1))), |g, k| { go(g, k); if g.active == me && g.attack_ahead() { g.attack_now() } }) };
                go(self, k);
            }
            Fx::BlockingToken { name } => {
                let id = self.enter(self.db.index[name], me, me, 0, false, false, None);
                self.named.third.blockers.push((id, c.src.id));
            }
            Fx::LateCombat => { say!(self, "    another combat and main phase follow the second main phase"); self.named.third.late += 1 }
            Fx::Shelve { name } => {
                let src = c.src.id;
                if self.idx(src).is_none() { return }
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].id != src && g.bf[i].types & LAND == 0).map(|i| g.bf[i].id).collect::<Vec<_>>();
                let n = of(self).len();
                // (what is worth less than a 1/1, and what comes back to do something once more: not in a trial of a trial)
                let hint = |g: &Game| of(g).into_iter().filter(|&x| g.idx(x).is_some_and(|i| g.perm_value(i) < 1.2 && g.bf[i].attached == 0)).collect();
                let ids = self.choose_perms(me, "Exile which of your # until it leaves?", about, of, 0, n, hint);
                static UNTIL: Fx = Fx::Remove { how: How::ExileUntil, to: Sel::It };
                let mut k = 0;
                for id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    let mut x = Ctx { it: self.view(i), used: vec![], ..Game::again(c) };
                    self.apply(&UNTIL, &mut x);
                    if self.idx(id).is_none() { k += 1 }
                }
                let t = self.db.index[name];
                self.as_one(|g| for _ in 0..k { g.enter(t, me, me, 0, false, false, None); });
            }
            Fx::TopFree => {
                let Some(&card) = self.pl[me as usize].library.last() else { return };
                // (what a trial sees there is drawn at random)
                let card = if self.hidden && !self.top_known(me) { self.top_unknown(me); *self.pl[me as usize].library.last().unwrap() } else { card };
                self.pl[me as usize].known_top = true;
                if self.def(card).types & LAND != 0 || !self.castable_free(me, card) { return }
                let go = |g: &mut Game| { g.pop_top(me); g.place = Some(Place::Library); g.cast_free(me, card, me, After::Graveyard, false, false) };
                let title = self.titled(me, || format!("Cast {} without paying its mana cost?", self.def(card).name));
                if self.ask_each(me, &title, Some(card), 2, |_, k| yes_no(k), |g, k| if k == 0 { go(g) }) == 0 { self.done = 1; go(self) }
            }
            Fx::Comeuppance => {
                if c.n <= 0 { return }
                match self.idx(c.it.id) {
                    Some(i) if self.bf[i].types & CREATURE != 0 => self.dmg_perm(i, c.n, &c.src),
                    _ => if c.it.types & CREATURE == 0 { self.dmg_player(c.it.ctrl, c.n, &c.src, false) },
                }
            }
            Fx::CastOld => {
                if self.idx(c.src.id).is_none_or(|i| self.bf[i].ticks > 0) || self.depth > 0 { return }
                // (no trials within trials)
                // (as if each had flashback for its mana cost, right now)
                let was = (self.pl[me as usize].flash, self.pl[me as usize].flashy.clone());
                let q = &mut self.pl[me as usize];
                q.flash = true;
                let of: Vec<CardId> = q.gy.iter().copied().filter(|&k| self.db.cards.get(k as usize).is_some_and(|d| d.types & (INSTANT | SORCERY) != 0)).collect();
                q.flashy = of.clone();
                let full = self.is_human(me);
                let all: Vec<Action> = self.actions_of(me, true, full).into_iter().filter(|a| a.cast().is_some_and(|(f, _)| matches!(f, From::Gy(_)) && self.from_card(me, f).is_some_and(|k| of.contains(&k)))).collect();
                let title = self.titled(me, || "Cast which card from the graveyard?".to_string());
                let k = if all.is_empty() || self.depth > 0 { all.len() } else { self.ask_each(me, &title, about, all.len() + 1, |g, k| match all.get(k) { Some(a) => Pick::Text({ let (f, x) = a.cast().unwrap(); let n = &g.def(g.from_card(me, f).unwrap()).name; if x == 0 { n.clone() } else { format!("{n} (X or mode {x})") } }), None => Pick::Text("None".into()) }, |g, k| if let Some(&a) = all.get(k) { g.act(me, a) }) };
                if let Some(&a) = all.get(k) {
                    let card = a.cast().and_then(|(f, _)| self.from_card(me, f)).unwrap();
                    self.pl[me as usize].flashy = vec![card];
                    if let Some(i) = self.idx(c.src.id) { self.bf[i].ticks = 1 }
                    self.act(me, a);
                }
                (self.pl[me as usize].flash, self.pl[me as usize].flashy) = was;
            }
            Fx::LetX { n, fx } => { let was = c.x; c.x = self.num(n, c); self.run(fx, c); c.x = was }
            Fx::Muzzle { who } => for q in self.players(who, c) { say!(self, "    {} can't cast spells this turn", self.name(q)); self.pl[q as usize].sealed = true },
            Fx::Scar { kind, sub } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & LAND != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let basics = self.db.basics();
                // (a land that isn't an Island yet, of one's own; or the best land of somebody else)
                let hint = |g: &Game| {
                    let of = of(g).into_iter().filter(|&i| g.kind_on(&g.bf[i], *kind) == 0);
                    if !sub.is_empty() { let k = g.db.sub_bit(sub); return of.filter(|&i| g.bf[i].ctrl == me).max_by_key(|&i| (g.bf[i].subs & k == 0, g.bf[i].id)) }
                    let w = g.weights(me);
                    of.filter(|&i| g.bf[i].ctrl != me).max_by(|&a, &b| { let v = |i: usize| w[g.bf[i].ctrl as usize] * (1.0 + g.perm_value(i) + if g.bf[i].subs & basics == 0 { 1.0 } else { 0.0 }); v(a).total_cmp(&v(b)) })
                };
                let Some(i) = self.choose_perm(me, "Put the counter on which land?", about, false, of, |g| hint(g).or_else(|| of(g).into_iter().find(|&i| g.bf[i].ctrl != me))) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    a {} counter on {}", kind.0, self.def(self.bf[i].card).name);
                self.put_kind(i, *kind, 1, me);
                let subs = if sub.is_empty() { 0 } else { self.db.sub_bit(sub) };
                self.bf[i].shapes.push(blocks::Shape { subs, scar: Some(*kind), waste: sub.is_empty(), lasting: true, ..Default::default() });
                self.refresh();
            }
            Fx::EndTurn => { say!(self, "    the turn ends"); self.queue.clear(); self.named.third.ended = true }
            _ => unreachable!(),
        }
    }
}
