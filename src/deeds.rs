//! What only a card or two do (`Fx::Deed`), and what has to be remembered for it (`Deeds`, `named.six.deeds`). The entries are in data/cards/common.json, the tests in src/tests/named6.rs. A child module of game.rs.
use super::*;
use crate::human::{or_none, yes_no, Pick};
use crate::say;

#[derive(Clone, Default)]
pub(crate) struct Deeds {
    /// mana that goes when the upkeep ends
    burns: bool,
    /// what leaves at end of combat
    fleeting: Vec<(u32, How)>,
    /// hands that come back at the next end step: whose, the cards
    jar: Vec<(u8, Vec<CardId>)>,
    /// whose promise it is, about whom, made in this turn, by what, and what happens: if they didn't attack, and if they did (`Deed::Faramir`)
    promises: Vec<(u8, u8, u32, View, &'static [Fx], &'static [Fx])>,
    /// who was dealt combat damage by a Gollum in this game (bits)
    stalked: u8,
    /// by player: whom their Assassins have attacked this turn (bits)
    hunted: [u8; 8],
    /// the same for all creatures: whom they have attacked, no planeswalker
    struck: [u8; 8],
    /// Auras that have left: what they were on, which, whose
    worn: Vec<(u32, u32, u8)>,
    /// by player: artifact spells to come that have sunburst
    pub(super) suns: [i32; 8],
    /// creatures that have dealt combat damage to a player in this combat
    pub(super) hitters: Vec<(u32, u8)>,
    /// cards in exile with page counters, and whose they are
    pub(super) pages: Vec<(CardId, u8)>,
    /// when the second one leaves, the first becomes this
    friends: Vec<(u32, u32, CardId)>,
    /// (`Rules::nemesis`) the player chosen for it
    rivals: Vec<(u32, u8)>,
    /// cards that enter from exile as something else: owner, who controls it, the face
    origins: Vec<(CardId, u8, u8, CardId)>,
    /// cards that players still draw, because they have lost control of something
    owed: Vec<(u8, i32)>,
    /// tokens, and the cards in exile that go to the graveyard when these leave
    ghosts: Vec<(u32, CardId)>,
    /// the damage on what has left
    wounds: Vec<(u32, i32)>,
    /// (bits) whose permanents have neither ward nor protection this turn
    pub(super) open: u8,
    /// damage is being dealt to what takes all of it
    taking: bool,
    /// this turn was added by an effect
    pub(super) extra: bool,
}

impl Deeds { pub(super) fn wounds_of(&self, id: u32) -> i32 { self.wounds.iter().rev().find(|x| x.0 == id && id != 0).map_or(0, |x| x.1) } }

impl Game {
    // ---- when
    pub(super) fn deeds_turn(&mut self) { let d = &mut self.named.six.deeds; (d.hunted, d.struck, d.suns, d.open) = ([0; 8], [0; 8], [0; 8], 0); d.hitters.clear() }
    /// Before anybody acts again.
    pub(super) fn deeds_settle(&mut self) {
        for (q, n) in std::mem::take(&mut self.named.six.deeds.owed) { if self.pl[q as usize].alive { self.draw(q, n) } }
        for (card, owner, p, face) in std::mem::take(&mut self.named.six.deeds.origins) {
            let Some(k) = self.pl[owner as usize].gone.iter().rposition(|&x| x == card) else { continue };
            self.pl[owner as usize].gone.remove(k);
            say!(self, "    {} enters as {}", self.def(card).name, self.def(face).name);
            (self.place, self.back_of) = (Some(Place::Exile), Some(card));
            let id = self.enter(face, owner, p, 0, false, false, None);
            if let Some(i) = self.idx(id) { self.bf[i].finality = true }
        }
        if !self.named.six.deeds.ghosts.is_empty() {
            let there: Vec<u32> = self.bf.iter().map(|m| m.id).chain(self.phased.iter().flat_map(|x| x.perms.iter().map(|m| m.id))).collect();
            let (stay, go): (Vec<_>, Vec<_>) = std::mem::take(&mut self.named.six.deeds.ghosts).into_iter().partition(|x| there.contains(&x.0));
            self.named.six.deeds.ghosts = stay;
            for (_, card) in go { for q in 0..self.pl.len() { if let Some(k) = self.pl[q].gone.iter().rposition(|&x| x == card) { self.pl[q].gone.remove(k); self.to_gy(q as u8, card); break } } }
        }
        if !self.named.six.deeds.friends.is_empty() {
            let there: Vec<u32> = self.bf.iter().map(|m| m.id).chain(self.phased.iter().flat_map(|x| x.perms.iter().map(|m| m.id))).collect();
            let (go, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut self.named.six.deeds.friends).into_iter().filter(|x| there.contains(&x.0)).partition(|x| !there.contains(&x.1));
            self.named.six.deeds.friends = stay;
            for (id, _, face) in go {
                let Some(i) = self.idx(id) else { continue };
                let p = self.bf[i].ctrl;
                say!(self, "    {} becomes {}", self.def(self.bf[i].card).name, self.def(face).name);
                self.turn_into(i, face);
                self.refresh();
                if self.def(face).r.nemesis {
                    let of = self.opps(p);
                    if let Some(q) = self.choose_player(p, "Which opponent? When that player loses the game, you win.", Some(face), &of, |g| of.iter().copied().min_by_key(|&q| g.pl[q as usize].life)) { say!(self, "    {} chooses {}", self.name(p), self.name(q)); self.named.six.deeds.rivals.push((id, q)) }
                }
            }
        }
    }
    /// The Lesson's price, or none of its own, if this card has flashback by a permanent in its player's own turn.
    pub(super) fn lesson(&self, p: u8, card: CardId) -> Option<Option<Cost>> {
        if self.active != p || self.def(card).types & (INSTANT | SORCERY) == 0 { return None }
        let k = self.bf.iter().find(|m| m.ctrl == p && !m.blank && self.def(m.card).r.flash_own.is_some()).and_then(|m| self.def(m.card).r.flash_own)?;
        Some(self.def(card).kind_of("Lesson").then_some(k))
    }
    /// What takes all damage to p and p's other permanents (`but`: one of them).
    pub(super) fn takes_all(&self, p: u8, but: u32) -> Option<usize> {
        if self.named.six.deeds.taking { return None }
        self.bf.iter().position(|m| m.ctrl == p && m.id != but && !m.blank && self.def(m.card).r.soaks_all)
    }
    pub(super) fn taken(&mut self, i: usize, n: i32, src: &View) {
        self.named.six.deeds.taking = true;
        say!(self, "    {} takes {n} damage", self.def(self.bf[i].card).name);
        self.hit_perm(i, n, src);
        self.named.six.deeds.taking = false;
    }
    /// `was` has lost control of the permanent at i.
    pub(super) fn control_lost(&mut self, i: usize, was: u8) { let n = self.def(self.bf[i].card).r.forsaken; if n > 0 && !self.bf[i].blank { self.named.six.deeds.owed.push((was, n)) } }
    pub(super) fn wounded_left(&mut self, m: &Perm) {
        let n = self.def(m.card).r.forsaken;
        if n > 0 && !m.blank { self.named.six.deeds.owed.push((m.ctrl, n)) }
        if m.dmg > 0 && m.types & CREATURE != 0 { let l = &mut self.named.six.deeds.wounds; if l.len() > 60 { l.drain(..30); } l.push((m.id, m.dmg)) }
    }
    /// After the triggers of the upkeep.
    pub(super) fn upkeep_ends(&mut self) { if std::mem::take(&mut self.named.six.deeds.burns) { self.empty_pools() } }
    pub(super) fn combat_ends(&mut self) {
        self.named.six.deeds.hitters.clear();
        for (id, how) in std::mem::take(&mut self.named.six.deeds.fleeting) {
            let Some(i) = self.idx(id) else { continue };
            if how != How::Sacrifice { self.leave(i, how) } else if self.sacrificable(i) { self.sacrificed(i); }
        }
    }
    /// The end step begins.
    pub(super) fn deeds_end(&mut self) {
        for (q, cards) in std::mem::take(&mut self.named.six.deeds.jar) {
            if !self.pl[q as usize].alive { continue }
            let all: Vec<usize> = (0..self.pl[q as usize].hand.len()).collect();
            self.discard_these(q, all);
            say!(self, "    {} takes {} cards back", self.name(q), cards.len());
            self.pl[q as usize].hand.extend(cards);
        }
        let (a, turn) = (self.active, self.turn);
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.named.six.deeds.promises).into_iter().filter(|x| self.pl[x.0 as usize].alive && self.pl[x.1 as usize].alive).partition(|x| x.1 == a && x.2 < turn);
        self.named.six.deeds.promises = wait;
        for (p, q, _, v, calm, fought) in due {
            let mut c = self.ctx(p, v);
            self.run(if self.named.six.deeds.struck[q as usize & 7] >> p & 1 == 1 { fought } else { calm }, &mut c);
        }
    }
    /// Creatures attack: whom an Assassin goes for.
    pub(super) fn hunts_now(&mut self, att: &[(u32, u8)]) {
        for &(id, q) in att { if let Some(i) = self.idx(id) { let m = &self.bf[i]; if q < 8 && m.at == 0 { self.named.six.deeds.struck[m.ctrl as usize & 7] |= 1 << q } if q < 8 && m.at == 0 && m.subs & self.db.sub_bit("Assassin") != 0 { self.named.six.deeds.hunted[m.ctrl as usize & 7] |= 1 << q } } }
    }
    /// q is out: has somebody won by that (Ramses)?
    pub(super) fn hunted_down(&mut self, q: u8) {
        let rival = self.named.six.deeds.rivals.iter().filter(|x| x.1 == q).find_map(|x| self.idx(x.0).filter(|&i| !self.bf[i].blank && self.def(self.bf[i].card).r.nemesis)).map(|i| self.bf[i].ctrl);
        for p in self.alive() {
            if rival == Some(p) && !self.cant_win(p) || self.named.six.deeds.hunted[p as usize & 7] >> q & 1 == 1 && self.has(p, |r| r.ramses) && !self.cant_win(p) {
                say!(self, "    {} wins the game by that", self.name(p));
                for o in self.opps(p) { self.pl[o as usize].life = self.pl[o as usize].life.min(0) }
                return;
            }
        }
    }
    pub(crate) fn crew_told(&mut self, id: u32) {
        if self.any.named { if let Some(i) = self.idx(id) { let v = self.view(i); self.emit(Ev::Crewed, v, v.ctrl) } }
    }
    /// A loyalty ability at a time when no sorcery could be cast: only in the turn the planeswalker entered (The Wandering Emperor).
    pub(super) fn too_late(&self, p: u8, a: Action) -> bool {
        let Action::Ability(id, k, _) = a else { return false };
        if self.active == p && !self.aside && self.phase != Phase::Combat && self.stack.is_empty() { return false }
        let Some(i) = self.idx(id) else { return false };
        self.def(self.bf[i].card).r.loyal_new && self.bf[i].born != self.turn && self.act_at(i, k).is_some_and(|a| a.loyalty.is_some()) && !self.has(p, |r| r.loyal_any)
    }
    /// The colours that basic lands of p's could make.
    pub(super) fn basic_hues(&self, p: u8) -> u8 { self.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0 && self.def(m.card).types & BASIC != 0).fold(0, |k, m| k | self.def(m.card).r.mana.iter().fold(0, |k, a| k | self.makes(p, a)) | [self.db.plains, self.db.island, self.db.swamp, self.db.mountain, self.db.forest].iter().enumerate().fold(0, |k, (n, &s)| if m.subs & s != 0 { k | 1 << n } else { k })) & 31 }
    /// How often in all somebody's creatures explore when they would once.
    pub(super) fn explores(&self, p: u8) -> i32 { if !self.any.named { return 1 } 1 << self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.explores_twice).count().min(4) }
    pub(super) fn sharp_mind(&mut self, p: u8) { if self.any.named { let n = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.connives_more).count(); if n > 0 { self.draw(p, n as i32) } } }
    pub(super) fn devout_more(&self, p: u8) -> i32 { if self.any.named { self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.devout).count() as i32 } else { 0 } }
    pub(super) fn loyal_more(&self, p: u8, id: u32) -> i32 { if self.any.named { self.bf.iter().filter(|m| m.ctrl == p && m.id != id && !m.blank).map(|m| self.def(m.card).r.loyal_more).sum() } else { 0 } }
    /// The Auras of p's that were on "it".
    pub(super) fn auras_of(&self, p: u8, id: u32) -> i32 {
        let aura = |k: CardId| self.def(k).r.equip.as_ref().is_some_and(|q| q.aura.is_some());
        let mut of: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && m.attached == id && id != 0 && aura(m.card)).map(|m| m.id).collect();
        of.extend(self.named.six.deeds.worn.iter().filter(|x| x.0 == id && x.2 == p && id != 0).map(|x| x.1));
        of.sort(); of.dedup();
        of.len() as i32
    }

    /// A permanent leaves, with an Aura on it or as one.
    pub(super) fn auras_left(&mut self, m: &Perm) {
        let aura = |g: &Game, m: &Perm| m.attached != 0 && g.def(m.card).r.equip.as_ref().is_some_and(|q| q.aura.is_some());
        let mut new: Vec<(u32, u32, u8)> = self.bf.iter().filter(|a| a.attached == m.id && aura(self, a)).map(|a| (m.id, a.id, a.ctrl)).collect();
        if aura(self, m) { new.push((m.attached, m.id, m.ctrl)) }
        if new.is_empty() { return }
        let l = &mut self.named.six.deeds.worn;
        if l.len() > 80 { l.drain(..40); }
        l.extend(new);
    }
    fn surveils(&mut self, me: u8, n: i32, about: Option<CardId>) {
        if self.is_human(me) {
            let seen: Vec<CardId> = (0..n).filter_map(|_| self.pop_top(me)).collect();
            let (go, stay) = self.sift(me, "Put which of the top cards into your graveyard?", about, seen.clone(), |g| (0..seen.len()).take_while(|&k| !g.wants_on_top(me, seen[k])).collect());
            self.pl[me as usize].library.extend(stay.into_iter().rev());
            for k in go { say!(self, "    puts {} into the graveyard", self.def(k).name); self.to_gy(me, k) }
        } else {
            for _ in 0..n {
                let Some(k) = self.pop_top(me) else { break };
                if self.wants_on_top(me, k) { self.pl[me as usize].library.push(k); break }
                say!(self, "    puts {} into the graveyard", self.def(k).name);
                self.to_gy(me, k);
            }
        }
        self.tell_of(Ev::Surveiled, me, n)
    }

    /// Pays it if that is possible.
    fn settles(&mut self, p: u8, cost: &Cost, spell: Option<&View>) -> bool { let ok = self.can_pay(p, cost, spell, 0); if ok { self.pay(p, cost, spell, 0); } ok }

    // ---- the effects
    /// A copy of a card in exile may be cast: for nothing, or for its cost and `pay` life.
    fn cast_the_copy(&mut self, me: u8, card: CardId, pay: Option<i32>, about: Option<CardId>) {
        if !self.castable_free(me, card) { return }
        if pay.is_some() && self.def(card).cost.x > 0 { return }
        self.named.six.mint = Some(card);
        match pay {
            None => { self.cast_one(me, &mut vec![(card, me)], 99, After::Nowhere); }
            Some(life) => {
                let v = self.card_view(card, me);
                let cost = self.def(card).cost;
                if !self.can_pay(me, &cost, Some(&v), 0) { self.named.six.mint = None; return }
                let go = |g: &mut Game, k: usize| if k == 0 && g.settles(me, &cost, Some(&v)) { g.cast_free(me, card, me, After::Nowhere, false, false); g.lose_life(me, life) };
                let title = format!("Cast the copy of {}? (You lose {life} life.)", self.def(card).name);
                let k = self.ask_each(me, &title, about, 2, |_, k| yes_no(k), go);
                go(self, k);
            }
        }
        self.named.six.mint = None;
        self.settle();
    }
    /// A countered spell is exiled and may be cast for nothing.
    pub(super) fn taken_over(&mut self, me: u8, card: CardId, owner: u8) {
        say!(self, "    {} is exiled", self.def(card).name);
        let mut of = vec![(card, owner)];
        self.place = Some(Place::Exile);
        self.cast_one(me, &mut of, 99, After::Graveyard);
        self.place = None;
        for (k, q) in of { if self.deck(q).leads(k) { self.go_home(q, k) } else { self.pl[q as usize].gone.push(k) } }
    }
    /// The top card of q's library goes into exile.
    fn unearthed(&mut self, q: u8) -> Option<CardId> {
        let k = self.pop_top(q)?;
        say!(self, "    {} is exiled", self.def(k).name);
        Some(k)
    }
    /// Permanents that came since then.
    fn since_then(&self, was: &[u32]) -> Vec<u32> { self.bf.iter().map(|m| m.id).filter(|x| !was.contains(x)).collect() }

    pub(super) fn apply_deed(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let Fx::Deed { what, n, f, own, pay, name, fx: then, other } = fx else { return };
        let (me, about, src) = (c.ctrl, Some(c.src.card), c.src.id);
        let w = self.weights(me);
        match what {
            Deed::AnyMany => {
                let ids: Vec<u32> = (0..self.bf.len()).filter(|&i| self.targetable(i, me) && self.fits_at(f, i, me, src)).map(|i| self.bf[i].id).collect();
                let of: Vec<Pick> = ids.iter().map(|&x| Pick::Perm(x)).collect();
                let k = self.choose_some(me, "Which ones? (Any number of targets.)", about, &of, 0, of.len(), |g| (0..ids.len()).filter(|&k| g.idx(ids[k]).is_some_and(|i| g.side(i) == me)).collect());
                for x in k { if let Some(i) = self.idx(ids[x]).and_then(|i| self.targeted(i, me)) { let it = self.view(i); self.run(then, &mut Ctx { it, ..Game::again(c) }) } }
            }
            Deed::Akroma => {
                const LIST: [u64; 12] = [FLYING, FIRST, DOUBLE, DEATHTOUCH, HASTE, HEXPROOF, INDESTRUCTIBLE, LIFELINK, MENACE, REACH, TRAMPLE, VIGILANCE];
                for i in 0..self.bf.len() {
                    let m = &self.bf[i];
                    if m.ctrl != me || m.id == src || m.types & CREATURE == 0 { continue }
                    let n = LIST.iter().filter(|&&k| m.kw & k != 0).count() as i32 + self.shielded_by_colour(i) as i32 + self.has_partner(i) as i32;
                    (self.bf[i].tp, self.bf[i].tt) = (self.bf[i].tp + n, self.bf[i].tt + n);
                }
                self.refresh();
            }
            Deed::Braid => if let Some(i) = self.idx(src) {
                self.bf[i].age += 1;
                let n = self.bf[i].age;
                self.add_mana(me, n, 'R', false, false);
                self.named.six.deeds.burns = true;
            },
            Deed::BackAgain => if self.idx(c.it.id).is_some() { self.flicker(&[c.it.id], me, false, false) },
            Deed::CopyGrave => {
                let most = self.num(n, c);
                let who: Vec<u8> = if *own { vec![me] } else { self.open_players(me, true) };
                let free = *pay == 0;
                let mut of: Vec<(CardId, u8)> = vec![];
                for q in who { for &k in &self.pl[q as usize].gy { if !of.contains(&(k, q)) && (*own || self.def(k).mv <= most) && self.fits(f, &self.card_view(k, q), me, 0) { of.push((k, q)) } } }
                of.sort_by_key(|&(k, q)| (-self.def(k).mv, k, q));
                if !self.is_human(me) { of.retain(|x| self.castable_free(me, x.0) && (free || self.can_pay(me, &self.def(x.0).cost, None, 0))); of.truncate(5) }
                if of.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(&(card, q)) = of.get(k) {
                    let l = &mut g.pl[q as usize].gy;
                    let Some(at) = l.iter().rposition(|&x| x == card) else { return };
                    l.remove(at);
                    g.pl[q as usize].gone.push(card);
                    say!(g, "    exiles {} from {}'s graveyard", g.def(card).name, g.name(q));
                    g.cast_the_copy(me, card, (!free).then_some(*pay), about);
                };
                // ("target card": only the free one has to have one)
                let end = of.len() + !free as usize;
                let k = if self.depth >= 2 { 0 } else { self.ask_each(me, "Exile and copy which card?", about, end, |g, k| or_none(of.get(k).map(|x| Pick::Card(x.0).with(format!("{}'s graveyard", g.name(x.1))))), go) };
                if let Some(x) = of.get(k) { if x.1 != me { self.crime(me) } }
                go(self, k);
            }
            Deed::Crucible => {
                let of: Vec<usize> = (0..self.pl[me as usize].gy.len()).filter(|&k| self.def(self.pl[me as usize].gy[k]).types & LAND == 0).collect();
                if of.is_empty() { return }
                let k = of[self.rng.below(of.len())];
                let card = self.pl[me as usize].gy.remove(k);
                self.pl[me as usize].gone.push(card);
                say!(self, "    exiles {} and copies it", self.def(card).name);
                self.cast_the_copy(me, card, None, about);
            }
            Deed::Cruelclaw => {
                let card = loop {
                    let Some(k) = self.unearthed(me) else { return };
                    if self.def(k).types & LAND == 0 { break k }
                    self.pl[me as usize].gone.push(k);
                };
                let go = |g: &mut Game, k: usize| if k == 0 && g.discard_worst(me).is_some() { g.place = Some(Place::Exile); g.cast_free(me, card, me, After::Graveyard, false, false); g.place = None; } else { g.pl[me as usize].gone.push(card) };
                let may = !self.pl[me as usize].hand.is_empty() && self.castable_free(me, card);
                let title = format!("Discard a card to cast {}?", self.def(card).name);
                let k = if may { self.ask_each(me, &title, about, 2, |_, k| yes_no(k), go) } else { 1 };
                go(self, k);
            }
            Deed::Vaan => {
                let q = c.that;
                let Some(card) = self.unearthed(q) else { return };
                let (till, land) = (self.turn, self.def(card).types & LAND != 0);
                self.pl[me as usize].exile.push(Playable { card, until: till, burn: 0, free: false, owner: q, any: false, by: 0 });
                let at = self.pl[me as usize].exile.len() - 1;
                let d = self.def(card);
                let xs: Vec<i32> = if d.cost.x > 0 { (0..=12).rev().collect() } else { vec![d.plain_x(), 0] };
                let can = if land { None } else { xs.into_iter().map(|x| Action::Cast(From::Exile(at), x)).find(|&a| self.legal(me, a)) };
                let c1 = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| match can {
                    Some(a) if k == 0 => g.act(me, a),
                    _ => { let e = g.pl[me as usize].exile.pop(); if let Some(e) = e { g.pl[q as usize].gone.push(e.card) } g.run(then, &mut Game::again(&c1)) }
                };
                let title = format!("Cast {}? (If not, you get a Treasure.)", self.def(card).name);
                let k = if can.is_some() { self.ask_each(me, &title, about, 2, |_, k| yes_no(k), go) } else { 1 };
                go(self, k);
            }
            Deed::DreamHarvest => {
                let most = self.num(n, c);
                for q in self.opps(me) {
                    let mut sum = 0;
                    while sum < most {
                        let Some(card) = self.unearthed(q) else { break };
                        sum += self.def(card).mv;
                        if self.def(card).types & LAND != 0 { self.pl[q as usize].gone.push(card); continue }
                        let until = self.turn;
                        self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: true, owner: q, any: true, by: 0 });
                    }
                }
            }
            Deed::Dance => {
                self.shuffle_library(me);
                let (mut sum, mut cards): (i32, Vec<(CardId, u8)>) = (0, vec![]);
                while !self.over && sum <= 13 {
                    // (how likely the next card is too much, by what the deck is made of)
                    let left = 13 - sum;
                    let deck = &self.deck(me).cards;
                    let risk = deck.iter().filter(|&&k| self.def(k).mv > left).count() as f32 / deck.len().max(1) as f32;
                    let title = format!("Exile the next card? ({sum} of 13 so far)");
                    if !self.choose_may(me, &title, about, |_| risk < 0.13 || sum < 5) { break }
                    let Some(k) = self.unearthed(me) else { break };
                    sum += self.def(k).mv;
                    cards.push((k, me));
                }
                if sum <= 13 { while !self.over && self.pl[me as usize].alive && self.cast_one(me, &mut cards, 99, After::Graveyard) { self.settle() } } else { say!(self, "    {sum} is too much") }
                self.pl[me as usize].gone.extend(cards.iter().map(|x| x.0));
            }
            Deed::Faramir => {
                let of = self.opps(me);
                // (who is least likely to attack: a card)
                let Some(q) = self.choose_player(me, "Which opponent?", about, &of, |g| of.iter().copied().min_by(|&a, &b| g.weights(a)[me as usize].total_cmp(&g.weights(b)[me as usize]))) else { return };
                say!(self, "    chooses {}", self.name(q));
                self.named.six.deeds.promises.push((me, q, self.turn, c.src, then, other));
                if self.depth > 0 { self.draw(me, 1) }
            }
            Deed::Fireball => {
                let x = c.x;
                let spots: Vec<Pick> = self.open_players(me, true).into_iter().map(Pick::Player).chain((0..self.bf.len()).filter(|&i| self.bf[i].types & (CREATURE | PLANESWALKER) != 0 && self.targetable(i, me)).map(|i| Pick::Perm(self.bf[i].id))).collect();
                if spots.is_empty() { self.pl[me as usize].no_target = true; return }
                let bill = |k: usize| Cost { g: k.saturating_sub(1).min(200) as u8, ..Cost::default() };
                let most = (1..=spots.len().min(20)).take_while(|&k| self.can_pay(me, &bill(k), None, 0)).last().unwrap_or(1);
                let worth = |g: &Game, p: &Pick, d: i32| match *p {
                    Pick::Player(q) if q == me => -100.0,
                    Pick::Player(q) => if g.pl[q as usize].life <= d { 60.0 } else { 0.35 * d as f32 * (0.5 + w[q as usize]) },
                    Pick::Perm(id) => g.idx(id).map_or(-100.0, |i| { let m = &g.bf[i]; if g.side(i) == me { return -100.0 } let need = if m.types & CREATURE != 0 { m.t - m.dmg } else { m.charge }; if d >= need && m.kw & INDESTRUCTIBLE == 0 { g.riddance(i, me, &w) } else { 0.0 } }),
                    _ => -100.0,
                };
                let hint = |g: &Game| {
                    let mut best: (f32, Vec<usize>) = (f32::MIN, vec![0]);
                    for k in 1..=most.min(6) {
                        let mut v: Vec<(f32, usize)> = (0..spots.len()).map(|i| (worth(g, &spots[i], x / k as i32), i)).collect();
                        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                        v.truncate(k);
                        let s = v.iter().map(|x| x.0).sum::<f32>() - 0.3 * (k - 1) as f32;
                        if v.len() == k && s > best.0 { best = (s, v.into_iter().map(|x| x.1).collect()) }
                    }
                    best.1
                };
                let v = self.choose_some(me, "Damage to which targets? ({1} for each beyond the first)", about, &spots, 1, most, hint);
                let v = if v.is_empty() { return } else { v };
                if v.len() > 1 && !self.settles(me, &bill(v.len()), None) { return }
                let d = x / v.len() as i32;
                for k in v { match spots[k] {
                    Pick::Player(q) => { if q != me { self.crime(me) } say!(self, "    {d} damage to {}", self.name(q)); self.dmg_player(q, d, &c.src, false) }
                    Pick::Perm(id) => if let Some(i) = self.idx(id).and_then(|i| self.targeted(i, me)) { say!(self, "    {d} damage to {}", self.def(self.bf[i].card).name); self.dmg_perm(i, d, &c.src) },
                    _ => {}
                } }
            }
            Deed::Grandeur => for q in self.alive().into_iter().cycle().skip_while(|&q| q != me).take(self.alive().len()).collect::<Vec<_>>() {
                let here = self.bf.iter().filter(|m| m.owner == q && self.view(self.idx(m.id).unwrap()).commander).map(|m| self.def(m.card).mv).max();
                let n = self.at_home(q).map(|x| self.def(x.1).mv).max().into_iter().chain(here).max().unwrap_or(0);
                let have = self.pl[q as usize].hand.len() as i32;
                if n == 0 && have == 0 || !self.choose_may(q, &format!("Discard your hand and draw {n} cards?"), about, |g| n > have + (have > 0) as i32 && g.pl[q as usize].library.len() as i32 > n + 3) { continue }
                let all: Vec<usize> = (0..have as usize).collect();
                self.discard_these(q, all);
                self.draw(q, n);
            },
            Deed::Ragavan => {
                let was: Vec<u32> = self.bf.iter().map(|m| m.id).collect();
                let card = self.db.index[name];
                self.enter(card, me, me, 0, true, false, Some(c.that));
                for x in self.since_then(&was) { self.named.six.deeds.fleeting.push((x, How::Exile)) }
            }
            Deed::Shredder => {
                let Some(i) = self.idx(src) else { return };
                let (was, common): (Vec<u32>, bool) = (self.bf.iter().map(|m| m.id).collect(), std::mem::replace(&mut self.bf[i].common, true));
                for q in self.opps(me).into_iter().filter(|&q| q != c.that).collect::<Vec<_>>() { self.copy_token(src, me, 1, false, Some(q), None) }
                if let Some(i) = self.idx(src) { self.bf[i].common = common }
                for x in self.since_then(&was) { self.named.six.deeds.fleeting.push((x, How::Sacrifice)) }
            }
            Deed::Throw => {
                let mut ids: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.fits_at(f, i, me, src) && self.sacrificable(i)).map(|i| self.bf[i].id).collect();
                if ids.is_empty() { return }
                // (for a pilot: the best for what it brings, and the least)
                if !self.is_human(me) { ids.sort_by(|&a, &b| { let v = |x: u32| { let i = self.idx(x).unwrap(); 1.2 * self.bf[i].p as f32 - self.perm_value(i) }; v(b).total_cmp(&v(a)).then(a.cmp(&b)) }); ids.truncate(5) }
                let c1 = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| { let Some(i) = g.idx(ids[k]) else { return }; let it = g.view(i); if g.sacrificed(i) { g.run(then, &mut Ctx { it, ..Game::again(&c1) }) } };
                let k = self.ask_each(me, "Sacrifice which creature?", about, ids.len(), |_, k| Pick::Perm(ids[k]), go);
                go(self, k);
            }
            Deed::Oona => {
                let q = c.that;
                let x = c.x;
                // (the colour that is most to be seen of theirs)
                let seen = |g: &Game, k: usize| g.bf.iter().filter(|m| m.owner == q).map(|m| m.card).chain(g.pl[q as usize].gy.iter().copied()).filter(|&c| g.def(c).colors >> k & 1 == 1).count() + 3 * (g.deck(q).colors >> k & 1) as usize;
                const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];
                let k = self.ask_by(me, "Which color?", about, 5, |_, k| Pick::Text(NAMES[k].into()), |g| (0..5).max_by_key(|&k| (seen(g, k), 5 - k)).unwrap());
                let mut hits = 0;
                for _ in 0..x { let Some(card) = self.pop_top(q) else { break }; hits += (self.def(card).colors >> k & 1) as i32; self.pl[q as usize].gone.push(card) }
                say!(self, "    {} exiles {x} cards, {hits} of them {}", self.name(q), NAMES[k].to_lowercase());
                for _ in 0..hits { self.run(then, &mut Game::again(c)) }
            }
            Deed::Friends => {
                let all: Vec<u8> = self.alive().into_iter().cycle().skip_while(|&q| q != me).take(self.alive().len()).collect();
                let mut friend = vec![];
                for &q in &all { let t = format!("Is {} a friend (or a foe)?", if q == me { "your own seat".into() } else { self.name(q).to_string() }); friend.push(self.choose_may(me, &t, about, |_| q == me)) }
                for good in [true, false] { for (k, &q) in all.iter().enumerate() { if friend[k] == good && self.pl[q as usize].alive { self.run(if good { then } else { other }, &mut Ctx { ctrl: q, that: q, ..Game::again(c) }) } } }
            }
            Deed::Rocco => {
                let until = self.turn + self.alive().len() as u32;
                for q in self.alive() { if let Some(card) = self.unearthed(q) { self.pl[q as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: q, any: false, by: 0 }) } }
            }
            Deed::MemoryJar => {
                for q in self.alive() {
                    let cards = std::mem::take(&mut self.pl[q as usize].hand);
                    self.named.six.deeds.jar.push((q, cards));
                }
                for q in self.alive() { self.draw(q, 7) }
            }
            Deed::Frillback => {
                let cost = Cost { c: [0, 0, 0, 0, 1], ..Cost::default() };
                let mut left: Vec<usize> = (0..then.len()).collect();
                let c1 = Ctx { used: vec![], ..Game::again(c) };
                while !left.is_empty() && !self.over && self.can_pay(me, &cost, None, 0) {
                    let go = |g: &mut Game, k: usize| if let Some(&m) = left.get(k) { if g.settles(me, &cost, None) { g.run(&then[m..m + 1], &mut Game::again(&c1)) } };
                    let k = self.ask_each(me, "Pay {G} for which one?", about, left.len() + 1, |g, k| or_none(left.get(k).map(|&m| Pick::Text(g.words(&then[m..m + 1])))), go);
                    if k >= left.len() { break }
                    go(self, k);
                    left.remove(k);
                }
            }
            Deed::TapFor => {
                let of: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && !self.bf[i].tapped && self.fits_at(f, i, me, src)).map(|i| self.bf[i].id).collect();
                let ns: Vec<i32> = (0..=of.len() as i32).collect();
                let k = self.choose_number(me, "Tap how many?", about, &ns, |_| of.len());
                for &x in &of[..k] { if let Some(i) = self.idx(x) { self.bf[i].tapped = true } }
                for _ in 0..k { let card = self.db.index[name]; self.enter(card, me, me, 0, false, false, None); }
            }
            Deed::Campfire => {
                let home: Vec<CardId> = self.at_home(me).map(|x| x.1).collect();
                for card in home { if self.call_out(me, card) { self.astray = true; self.pl[me as usize].hand.push(card) } }
                let leads: Vec<CardId> = self.pl[me as usize].gy.iter().copied().filter(|&k| self.deck(me).leads(k)).collect();
                for card in leads { let l = &mut self.pl[me as usize].gy; if let Some(k) = l.iter().position(|&x| x == card) { l.remove(k); self.pl[me as usize].hand.push(card) } }
                let gy = std::mem::take(&mut self.pl[me as usize].gy);
                say!(self, "    shuffles {} cards of the graveyard into the library", gy.len());
                self.pl[me as usize].library.extend(gy);
                self.shuffle_library(me);
            }
            Deed::Champions => {
                let q = self.active;
                if q == me { return }
                let x = self.pl[q as usize].hand.len() as i32;
                let cost = Cost { g: x.min(200) as u8, ..Cost::default() };
                let may = x == 0 || self.can_pay(q, &cost, None, 0);
                let paid = may && self.choose_may(q, &format!("Pay {{{x}}}? If not, your creatures can't attack {} this combat.", self.name(me)), about, |g| x == 0 || x <= 2 && g.bf.iter().any(|m| m.ctrl == q && m.types & CREATURE != 0 && !m.tapped && m.p >= 3)) && (x == 0 || self.settles(q, &cost, None));
                if !paid { self.leave_in_peace(q, me) }
            }
            Deed::TwoPiles => {
                let mut dead: Vec<u32> = vec![];
                for q in self.opps(me) {
                    let ids: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0).map(|i| self.bf[i].id).collect();
                    if ids.is_empty() { continue }
                    // (piles that are worth about as much, the dearest first)
                    let of: Vec<Pick> = ids.iter().map(|&x| Pick::Perm(x)).collect();
                    let first = self.choose_some(q, "Which creatures make up the first pile?", about, &of, 0, ids.len(), |g| {
                        let v = |k: usize| g.perm_value(g.idx(ids[k]).unwrap());
                        let mut o: Vec<usize> = (0..ids.len()).collect();
                        o.sort_by(|&a, &b| v(b).total_cmp(&v(a)).then(a.cmp(&b)));
                        let (mut a, mut s, mut t) = (vec![], 0.0, 0.0);
                        for k in o { if s <= t { s += v(k); a.push(k) } else { t += v(k) } }
                        a
                    });
                    let piles: [Vec<u32>; 2] = [first.iter().map(|&k| ids[k]).collect(), (0..ids.len()).filter(|k| !first.contains(k)).map(|k| ids[k]).collect()];
                    let sum = |g: &Game, l: &[u32]| l.iter().filter_map(|&x| g.idx(x)).filter(|&i| g.sacrificable(i)).map(|i| if g.side(i) == me { -g.perm_value(i) } else { g.perm_value(i) }).sum::<f32>();
                    let show = |g: &Game, k: usize| Pick::Text(if piles[k].is_empty() { "The empty pile".into() } else { piles[k].iter().filter_map(|&x| g.idx(x)).map(|i| g.def(g.bf[i].card).name.clone()).collect::<Vec<_>>().join(", ") });
                    let k = self.ask_by(me, &format!("Which pile does {} sacrifice?", self.name(q)), about, 2, show, |g| (sum(g, &piles[1]) > sum(g, &piles[0])) as usize);
                    dead.extend(piles[k].iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.sacrificable(i))));
                }
                self.go_together(&dead, How::Sacrifice, true);
            }
            Deed::Sarkhan => {
                let by: Vec<View> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.fits_at(f, i, me, src)).map(|i| self.view(i)).collect();
                for v in by { if let Some(i) = self.idx(c.it.id) { self.dmg_perm(i, 1, &v) } }
            }
            Deed::Digest => {
                let Some(i) = self.idx(src) else { return };
                let x = c.x;
                let of: Vec<usize> = (0..self.bf[i].exiled.len()).filter(|&k| self.def(self.bf[i].exiled[k].0).mv == x).collect();
                if of.is_empty() { return }
                let k = self.ask_by(me, "Put which card into its owner's graveyard?", about, of.len(), |g, k| Pick::Card(g.bf[i].exiled[of[k]].0), |_| 0);
                let (card, q) = self.bf[i].exiled.remove(of[k]);
                say!(self, "    {} goes to {}'s graveyard", self.def(card).name, self.name(q));
                self.to_gy(q, card);
                self.gain(me, x);
            }
            Deed::Assemble => {
                let Some(i) = self.idx(src) else { return };
                let mut ids: Vec<u32> = (0..self.bf.len()).filter(|&j| j != i && self.bf[j].ctrl == me && self.fits_at(f, j, me, src)).map(|j| self.bf[j].id).collect();
                if ids.len() < 4 { return }
                ids.sort_by(|&a, &b| self.perm_value(self.idx(a).unwrap()).total_cmp(&self.perm_value(self.idx(b).unwrap())).then(a.cmp(&b)));
                let of: Vec<Pick> = ids.iter().map(|&x| Pick::Perm(x)).collect();
                let v = self.choose_some(me, "Exile which four?", about, &of, 4, 4, |_| vec![0, 1, 2, 3]);
                let mut cards = vec![];
                for id in v.into_iter().map(|k| ids[k]) {
                    let Some(j) = self.idx(id) else { continue };
                    if !self.is_a_token(j) { let (k, q) = (self.bf[j].real(), self.bf[j].owner); for k in self.parts(k) { cards.push((k, q)) } }
                    self.leave(j, How::Exile);
                }
                if let Some(i) = self.idx(src) { self.leave(i, How::Exile) }
                let id = self.enter(self.db.index[name], me, me, 0, false, false, None);
                for (k, q) in cards { self.named.six.held.push((k, q, named6::Until6::Tapped(id))) }
            }
            Deed::Descend => {
                let q = c.that;
                let mut ids: Vec<u32> = self.named.six.deeds.hitters.iter().filter(|x| x.1 == q).map(|x| x.0).filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].ctrl == me && self.sacrificable(i))).collect();
                ids.sort(); ids.dedup();
                if ids.is_empty() { return }
                if !self.is_human(me) { ids.sort_by(|&a, &b| self.perm_value(self.idx(a).unwrap()).total_cmp(&self.perm_value(self.idx(b).unwrap())).then(a.cmp(&b))); ids.truncate(3) }
                let c1 = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| if let Some(i) = ids.get(k).and_then(|&x| g.idx(x)) { let it = g.view(i); if g.sacrificed(i) { g.run(then, &mut Ctx { it, ..Game::again(&c1) }) } };
                let k = self.ask_each(me, "Sacrifice which one, for a creature of a type of its own?", about, ids.len() + 1, |_, k| or_none(ids.get(k).map(|&x| Pick::Perm(x))), go);
                go(self, k);
            }
            Deed::Page => {
                let q = c.that;
                let gy = self.pl[q as usize].gy.clone();
                let of: Vec<CardId> = gy.iter().copied().filter(|&k| self.def(k).types & (INSTANT | SORCERY) != 0).collect();
                if of.is_empty() { return }
                let Some(k) = self.choose_card(me, &format!("Exile which card from {}'s graveyard?", self.name(q)), about, true, &of, |g| (0..of.len()).max_by_key(|&k| (g.castable_free(me, of[k]), g.def(of[k]).mv, std::cmp::Reverse(k)))) else { return };
                let l = &mut self.pl[q as usize].gy;
                let at = l.iter().rposition(|&x| x == of[k]).unwrap();
                l.remove(at);
                self.crime(me);
                say!(self, "    exiles {} with a page counter", self.def(of[k]).name);
                self.pl[q as usize].gone.push(of[k]);
                self.named.six.deeds.pages.push((of[k], q));
            }
            Deed::ReadPage => {
                let mut of: Vec<(CardId, u8)> = self.named.six.deeds.pages.iter().copied().filter(|x| self.pl[x.1 as usize].gone.contains(&x.0) && self.castable_free(me, x.0)).collect();
                of.sort_by_key(|x| (-self.def(x.0).mv, x.0)); of.dedup();
                if !self.is_human(me) { of.truncate(5) }
                let go = |g: &mut Game, k: usize| if let Some(&(card, q)) = of.get(k) {
                    let Some(at) = g.pl[q as usize].gone.iter().rposition(|&x| x == card) else { return };
                    g.pl[q as usize].gone.remove(at);
                    if let Some(j) = g.named.six.deeds.pages.iter().position(|&x| x == (card, q)) { g.named.six.deeds.pages.remove(j); }
                    g.place = Some(Place::Exile);
                    g.cast_free(me, card, q, After::Graveyard, false, false);
                    g.place = None;
                };
                if of.is_empty() { return }
                let k = self.ask_each(me, "Cast which card without paying its mana cost?", about, of.len() + 1, |_, k| or_none(of.get(k).map(|x| Pick::Card(x.0))), go);
                go(self, k);
            }
            Deed::Twilight => {
                let x = c.x;
                let mut seen: Vec<CardId> = (0..=x).map_while(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                say!(self, "    reveals {}", self.list_names(&seen));
                // ("a creature card and/or a land card": one of them at least)
                let mut one = false;
                for kind in [CREATURE, LAND] {
                    let of: Vec<CardId> = seen.iter().copied().filter(|&k| self.def(k).types & kind != 0).collect();
                    if of.is_empty() { continue }
                    let may = one || kind == CREATURE && seen.iter().any(|&k| self.def(k).types & LAND != 0);
                    let best = |g: &Game| (0..of.len()).max_by(|&a, &b| g.field_worth(of[a]).total_cmp(&g.field_worth(of[b])).then(b.cmp(&a)));
                    let Some(k) = self.choose_card(me, if kind == LAND { "Which land card?" } else { "Which creature card?" }, about, may, &of, best) else { continue };
                    one = true;
                    seen.remove(seen.iter().position(|&s| s == of[k]).unwrap());
                    if x >= 5 && self.choose_may(me, &format!("Put {} onto the battlefield? (Else into your hand.)", self.def(of[k]).name), about, |_| true) { self.place = Some(Place::Library); self.enter(of[k], me, me, 0, false, false, None); } else { self.pl[me as usize].hand.push(of[k]) }
                }
                self.to_bottom(me, seen);
            }
            Deed::Befriend => self.named.six.deeds.friends.push((src, c.it.id, self.db.index[name])),
            Deed::PlotTop => {
                let Some(&card) = self.pl[me as usize].library.last() else { return };
                if self.def(card).types & LAND != 0 || !self.settles(me, &self.def(card).cost, None) { return }
                self.pl[me as usize].library.pop();
                say!(self, "    plots {}", self.def(card).name);
                let by = sidisi::PLOTTED | self.turn;
                self.pl[me as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: true, owner: me, any: false, by });
            }
            Deed::Origins => if c.src.real != NO_CARD { self.named.six.deeds.origins.push((c.src.card, c.src.owner, me, self.db.index[name])) },
            Deed::RevealDraw => {
                let had = self.pl[me as usize].hand.len();
                self.draw(me, 1);
                if self.pl[me as usize].hand.len() <= had { return }
                let card = *self.pl[me as usize].hand.last().unwrap();
                let x = self.def(card).mv;
                say!(self, "    reveals {}", self.def(card).name);
                if let Some(i) = self.idx(c.it.id) { (self.bf[i].tp, self.bf[i].tt) = (self.bf[i].tp + x, self.bf[i].tt + x) }
                self.lose_life(me, x);
                self.refresh();
            }
            Deed::LaidBack => if let Some(id) = self.bf.iter().filter(|m| m.ctrl == me && m.card == c.it.card && m.copy).map(|m| m.id).max() { self.named.six.deeds.ghosts.push((id, c.it.card)) },
            Deed::Squander => {
                let d = self.def(c.it.card);
                let mut mask = d.r.mana.iter().fold(0, |k, a| k | if a.c == "C" { 32 } else { self.makes(me, a) & 31 });
                for (k, t) in [self.db.plains, self.db.island, self.db.swamp, self.db.mountain, self.db.forest].into_iter().enumerate() { if c.it.subs & t != 0 { mask |= 1 << k } }
                let of: Vec<usize> = (0..6).filter(|k| mask >> k & 1 == 1).collect();
                if of.is_empty() { return }
                const NAMES: [&str; 6] = ["White", "Blue", "Black", "Red", "Green", "Colorless"];
                let k = self.ask_each(me, "Add which mana?", about, of.len(), |_, k| Pick::Text(NAMES[of[k]].into()), |g, k| g.add_mana(me, 1, ['W', 'U', 'B', 'R', 'G', 'C'][of[k]], false, false));
                self.add_mana(me, 1, ['W', 'U', 'B', 'R', 'G', 'C'][of[k]], false, false);
            }
            Deed::Convert => {
                let (q, n) = (c.that, self.num(n, c));
                for _ in 0..n {
                    let Some(card) = self.pop_top(q) else { break };
                    say!(self, "    a card of {}'s library enters face down", self.name(q));
                    self.face_down = Some(card);
                    self.enter(self.db.index[name], q, me, 0, false, false, None);
                }
            }
            Deed::Mayhem => for q in self.opps(me) {
                if self.over { return }
                let (from, that) = (c.src, c.that);
                let go = |g: &mut Game, k: usize| if k == 0 { for p in [q, me] { let mut x = Ctx { that, ..g.ctx(p, from) }; g.run(then, &mut x) } };
                let k = self.ask_each(q, "Accept the tempting offer?", about, 2, |_, k| yes_no(k), go);
                say!(self, "    {} {}", self.name(q), if k == 0 { "accepts" } else { "declines" });
                go(self, k);
            },
            Deed::Expose => for q in self.opps(me) { self.named.six.deeds.open |= 1 << q },
            Deed::Stalk => self.named.six.deeds.stalked |= 1 << (c.that & 7),
            Deed::Stalked => { let n = self.num(&Num::LifeGained, c); for q in self.opps(me) { if self.named.six.deeds.stalked >> (q & 7) & 1 == 1 { self.lose_life(q, n) } } }
            Deed::SurveilN => { let n = self.num(n, c).clamp(0, 30); if n > 0 { self.surveils(me, n, about) } }
        }
    }
    fn is_a_token(&self, i: usize) -> bool { self.view(i).token || self.bf[i].copy }
    /// A keyword of protection (from colours, creatures ...): one for all of them.
    fn shielded_by_colour(&self, i: usize) -> bool { self.bf[i].kw & (PRO_RED | PRO_CREATURES) != 0 || (0..5).any(|k| self.guarded(i, 1 << k, 0)) }
    fn has_partner(&self, i: usize) -> bool { !self.bf[i].blank && self.def(self.bf[i].card).text.lines().any(|l| l == "Partner" || l.starts_with("Partner (") || l.starts_with("Partner with")) }
    pub(crate) fn deed_words(&self, fx: &Fx) -> String {
        let Fx::Deed { what, fx: then, name, .. } = fx else { return String::new() };
        match what {
            Deed::AnyMany => format!("for each of any number: {}", self.words(then)),
            Deed::Akroma => "+1/+1 for each keyword".into(),
            Deed::Braid => "add {R} for each age counter".into(),
            Deed::BackAgain => "exile it and return it".into(),
            Deed::CopyGrave => "exile a card from a graveyard and cast a copy".into(),
            Deed::Crucible => "exile a random card from your graveyard and cast a copy".into(),
            Deed::Cruelclaw => "exile cards down to a nonland card, cast it for a discarded card".into(),
            Deed::Vaan => "exile their top card and cast it, or a Treasure".into(),
            Deed::DreamHarvest => "exile cards from the opponents' libraries and cast them".into(),
            Deed::Dance => "exile cards up to 13 and cast them".into(),
            Deed::Faramir => "a card or three Soldiers at an opponent's end step".into(),
            Deed::Fireball => "X damage divided evenly".into(),
            Deed::Grandeur => "each player may discard their hand and draw".into(),
            Deed::Ragavan => "a token that attacks".into(),
            Deed::Shredder => "a copy that attacks each other opponent".into(),
            Deed::Throw => format!("sacrifice a creature: {}", self.words(then)),
            Deed::Oona => "they exile X cards, a Faerie Rogue for each of a color".into(),
            Deed::Friends => "friends and foes".into(),
            Deed::Rocco => "each player exiles a card and may play it".into(),
            Deed::MemoryJar => "each player draws seven cards for this turn".into(),
            Deed::Frillback => "pay {G} for each".into(),
            Deed::TapFor => "tap any number, a token for each".into(),
            Deed::Campfire => "your commanders to your hand, your graveyard into the library".into(),
            Deed::Champions => "they pay for each card in hand or can't attack you".into(),
            Deed::TwoPiles => "each opponent sacrifices one of two piles of creatures".into(),
            Deed::Sarkhan => "1 damage to it from each Dragon".into(),
            Deed::Stalk => "they have been hurt by Gollum".into(),
            Deed::Stalked => "each of them loses as much life as you have gained".into(),
            Deed::SurveilN => "surveil".into(),
            Deed::Digest => "a card exiled with it goes to the graveyard, you gain that much life".into(),
            Deed::Assemble => format!("exile it and four more: {name}"),
            Deed::Descend => "sacrifice one of them for a creature that shares a type".into(),
            Deed::Page => "exile an instant or sorcery with a page counter".into(),
            Deed::ReadPage => "cast a card with a page counter".into(),
            Deed::Twilight => "a creature and a land from the top of your library".into(),
            Deed::Befriend => "when it leaves, transform".into(),
            Deed::PlotTop => "plot the top card of your library".into(),
            Deed::Origins => "it returns transformed".into(),
            Deed::RevealDraw => "draw a card, +X/+X and lose X life".into(),
            Deed::LaidBack => "the exiled card goes to the graveyard".into(),
            Deed::Squander => "one mana of a type it could make".into(),
            Deed::Convert => format!("the top cards of their library become {name}"),
            Deed::Mayhem => "a tempting offer".into(),
            Deed::Expose => "their permanents have no ward and no protection".into(),
        }
    }
}
