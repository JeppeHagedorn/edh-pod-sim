//! The fourth round of cards by name: what a player or a creature can't do until later, mana that stays, protection from kinds of things, spells countered by what triggers
//! or enters, votes and secret choices, and effects of a card or two. What it remembers is `Four` (`named.four`, src/named.rs); the entries are in data/cards/common.json,
//! the tests in src/tests/names4.rs. A child module of game.rs.
use super::*;
use crate::human::{or_none, yes_no, Pick};
use crate::say;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct Four {
    /// creatures of the first player can't attack the second: made in that turn, over as the second one's next turn begins or (true) with the first one's own next turn
    peace: Vec<(u8, u8, bool, u32)>,
    /// permanents that have protection from sources of these card types this turn
    kinds: Vec<(u32, u8)>,
    /// the spell under a creature that has just entered is countered, not exiled (`Fx::Stutter`)
    stutter: bool,
    /// a spell that goes back to its owner's hand instead of resolving
    pub(super) returned: bool,
    /// the card that is being cast was foretold
    pub(super) foretold: Option<CardId>,
    /// only land creatures can attack in this combat / in so many of those to come
    pub(super) only_lands: bool,
    land_waits: i32,
    /// this turn (bits: players): attacked with a token / sacrificed a nontoken permanent
    tokens: u8,
    gave: u8,
    /// cards exiled with a Court: the Court, whose cards they are now
    court: Vec<(u32, CardId, u8)>,
    /// (Stensian Sanguinist) this creature, by that permanent
    blooded: Vec<(u32, u32)>,
    /// Equipment whose equip abilities cost {2} less
    handy: Vec<u32>,
    /// (worked out by `refresh`) stun counters that stay where they are
    stuns: Vec<(u32, i32)>,
    // ---- src/dungeons.rs
    /// who has the initiative; who has just taken it by damage and will venture
    pub(super) initiative: Option<u8>,
    pub(super) taken: Option<u8>,
    /// where a player is: the dungeon, the room, how many rooms so far / the dungeons that have been completed
    pub(super) dungeon: Vec<(u8, CardId, usize, i32)>,
    pub(super) completed: Vec<(u8, CardId)>,
    /// whose triggered ability is resolving
    pub(super) trig_of: Option<u8>,
    /// the card just exiled as a cost, until the permanent that asked for it enters
    pub(super) beheld: Option<(CardId, u8)>,
    /// permanents that can't be sacrificed this turn / that become their other face at the end of this combat
    pub(super) spared: Vec<u32>,
    pub(super) turning: Vec<u32>,
    /// (src/battles.rs) the other face that is being cast, and the card it belongs to
    pub(super) siege: Option<(CardId, CardId)>,
    /// (bits: players) dealt combat damage since their last turn
    pub(super) struck: u8,
    /// a spell that would go back to hand goes into the library, second from the top
    pub(super) tucks: bool,
}
/// (`Playable::by`) playable in turns in which its player attacked with a token / it is exiled again once it has been cast / with the id of what exiled it: as long as that is there
const VANGUARD: u32 = u32::MAX - 81;
pub(super) const POACHED: u32 = u32::MAX - 82;
const STRAYED: u32 = 1 << 23;
/// ... for {2} more
pub(super) const IMPOUNDED: u32 = u32::MAX - 83;
const HUES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];
const KINDS: [(u8, &str); 8] = [(CREATURE, "Creature"), (INSTANT, "Instant"), (SORCERY, "Sorcery"), (ARTIFACT, "Artifact"), (ENCHANTMENT, "Enchantment"), (PLANESWALKER, "Planeswalker"), (LAND, "Land"), (BATTLE, "Battle")];

impl Game {
    pub(super) fn names4_cond(&self, k: &Cond, c: &Ctx) -> bool {
        match k {
            Cond::BeforeDamage => self.phase != Phase::Main2 && !self.end_step,
            // (whoever controls the creature; one that has left counts only if it was c's own)
            Cond::LegendHit => self.pl[c.ctrl as usize].hits.iter().any(|v| v.legendary)
                || (0..self.bf.len()).any(|i| { let m = &self.bf[i]; m.hit != 0 && self.is_legend(m) && self.opps(c.ctrl).iter().any(|&q| m.hit >> q & 1 == 1) }),
            Cond::ItFree => self.idx(c.it.id).is_none_or(|i| !self.bf[i].was_cast || self.bf[i].paid <= 0),
            Cond::Unstruck => self.named.four.struck >> c.ctrl & 1 == 0,
            Cond::Completed => self.named.four.completed.iter().any(|x| x.0 == c.ctrl),
            Cond::Initiative => self.named.four.initiative == Some(c.ctrl),
            _ => false,
        }
    }
    /// A spell that isn't countered into the graveyard: to its owner's hand, or (`Rules::tucks`) into the library, second from the top.
    pub(super) fn sent_back(&mut self, p: u8, card: CardId) {
        let q = &mut self.pl[p as usize];
        if !std::mem::take(&mut self.named.four.tucks) { q.hand.push(card); return }
        let n = q.library.len();
        q.library.insert(n.saturating_sub(1), card);
    }
    pub(super) fn names4_num(&self, n: &Num, c: &Ctx) -> i32 {
        let q = &self.pl[c.ctrl as usize];
        match n {
            // (nobody else knows that hand)
            Num::HandPower(f) => q.hand.iter().filter(|&&k| self.fits(f, &self.card_view(k, c.ctrl), c.ctrl, u32::MAX)).map(|&k| self.def(k).p).max().unwrap_or(-1),
            Num::Pool(w) => COLORS.iter().enumerate().filter(|(_, h)| w.is_empty() || w.contains(**h)).map(|(k, _)| q.pool[k]).sum::<i32>() + if w.is_empty() { q.pool[5] } else { 0 },
            Num::Dungeons(w) => {
                let mut of: Vec<CardId> = self.named.four.completed.iter().filter(|x| x.0 == c.ctrl).map(|x| x.1).collect();
                if w == "unlike" { of.sort(); of.dedup() } else if !w.is_empty() { of.retain(|&k| self.def(k).name == *w) }
                of.len() as i32
            }
            _ => 0,
        }
    }
    // ---- turns
    pub(super) fn names4_turn(&mut self, p: u8) {
        let turn = self.turn;
        self.named.four.kinds.clear();
        self.named.four.spared.clear();
        self.named.four.blooded.clear();
        (self.named.four.tokens, self.named.four.gave, self.named.four.land_waits, self.named.four.returned) = (0, 0, 0, false);
        self.named.four.peace.retain(|x| !(x.1 == p && !x.2 && x.3 < turn));
    }
    pub(super) fn names4_ends(&mut self, p: u8) {
        self.named.four.struck &= !(1 << p);
        let turn = self.turn;
        self.named.four.peace.retain(|x| !(x.0 == p && x.2 && x.3 < turn));
    }
    /// A creature spell of p's was countered: what the next one was to enter with is gone with it.
    pub(super) fn ungrown(&mut self, p: u8, card: CardId) { if self.any.named && self.def(card).types & CREATURE != 0 { self.named.more.grown[p as usize & 7] = 0 } }
    /// Some trigger of p's returns spells that are being cast (Krark): it has to resolve before the spell does.
    pub(super) fn unspells(&self, p: u8) -> bool { self.any.named && self.has(p, |r| r.trig.iter().any(|t| format!("{:?}", t.fx).contains("Unspell"))) }
    /// q's creatures can't attack p now.
    /// (--- named6) q's creatures can't attack p until this turn of q's ends.
    pub(super) fn leave_in_peace(&mut self, q: u8, p: u8) { say!(self, "    {}'s creatures can't attack {}", self.name(q), self.name(p)); let t = self.turn; self.named.four.peace.push((q, p, true, t.saturating_sub(1))) }
    pub(super) fn at_peace(&self, q: u8, p: u8) -> bool { self.any.named && self.named.four.peace.iter().any(|x| x.0 == q && x.1 == p) }
    /// p can't gain life.
    pub(super) fn never_heals(&self, p: u8) -> bool {
        self.any.named && self.has(p, |r| r.no_gain_me)
    }

    /// Cards that would go to q's graveyard are exiled (an opponent's Leyline of the Void).
    pub(super) fn leylined(&self, q: u8) -> bool { self.any.named && self.bf.iter().any(|m| m.ctrl != q && !m.blank && self.def(m.card).r.leyline) }

    // ---- combat, cards in exile
    pub(super) fn land_combat(&mut self, more: bool) {
        let f = &mut self.named.four;
        f.only_lands = more && f.land_waits > 0;
        if f.only_lands { f.land_waits -= 1 }
        if !more { f.blooded.clear() }
    }
    /// May p play this card in exile now? (None: it isn't one of these.)
    pub(super) fn may_play4(&self, p: u8, e: &Playable) -> Option<bool> {
        match e.by {
            VANGUARD => Some(self.named.four.tokens >> p & 1 == 1),
            POACHED | IMPOUNDED => Some(true),
            x if x & !(STRAYED - 1) == STRAYED => Some(self.active == p && self.named.four.gave >> p & 1 == 1 && self.idx(x & (STRAYED - 1)).is_some_and(|i| self.bf[i].ctrl == p && !self.bf[i].blank)),
            // --- named6
            _ => self.may_play6(p, e),
        }
    }
    pub(super) fn arises(&self, card: CardId) -> bool { self.def(card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Arise { tapped: false, .. }))) }
    pub(super) fn handy(&self, p: u8, e: u32) -> bool { self.named.four.handy.contains(&e) && self.idx(e).is_some_and(|i| self.bf[i].ctrl == p) }
    pub(super) fn refresh_names4(&mut self) {
        // stun counters that can't be removed: those there were a moment ago are there again
        let of: Vec<u8> = self.bf.iter().filter(|m| !m.blank && self.def(m.card).r.no_wake).map(|m| m.ctrl).collect();
        if !of.is_empty() || !self.named.four.stuns.is_empty() {
            let was = std::mem::take(&mut self.named.four.stuns);
            if !of.is_empty() {
                for m in self.bf.iter_mut().filter(|m| of.iter().any(|&p| p != m.ctrl)) {
                    if let Some(x) = was.iter().find(|x| x.0 == m.id) { if m.stun < x.1 { m.stun = x.1 } }
                }
                self.named.four.stuns = self.bf.iter().filter(|m| m.stun > 0 && of.iter().any(|&p| p != m.ctrl)).map(|m| (m.id, m.stun)).collect();
            }
        }
        // creatures of the chosen type
        for p in 0..self.pl.len() as u8 {
            // --- named6 (Lifecraft Engine)
            if self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.crafts) { let (t, v) = (self.deck(p).tribe, self.db.sub_bit("Vehicle")); for m in self.bf.iter_mut().filter(|m| m.ctrl == p && m.types & CREATURE != 0 && m.subs & v != 0) { m.subs |= t } }
            if !self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.kindles) { continue }
            let t = self.deck(p).tribe;
            for m in self.bf.iter_mut().filter(|m| m.ctrl == p && m.types & CREATURE != 0) { m.subs |= t }
        }
    }

    // ---- costs
    /// The life that equipping with this costs.
    pub(super) fn equip_life(&self, card: CardId) -> i32 { self.def(card).r.equip.as_ref().map_or(0, |q| q.life) }
    /// p's spells that target a creature cost so much less.
    pub(super) fn less_on_creatures(&self, p: u8, i: usize) -> i32 {
        if !self.any.named || self.bf[i].types & CREATURE == 0 { return 0 }
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.cheap_beasts).sum()
    }
    /// What each attacker with counters on it costs who attacks q.
    pub(super) fn counter_toll(&self, i: usize, q: u8) -> i32 {
        if !self.any.named { return 0 }
        let k = self.bf.iter().filter(|m| m.ctrl == q && !m.blank && self.def(m.card).r.counter_toll).count() as i32;
        if k == 0 { 0 } else { k * self.kinds_on(&self.bf[i]).iter().map(|x| x.1).sum::<i32>() }
    }

    // ---- mana
    /// The pools empty: what each player keeps of what was there.
    pub(super) fn pool_after(&self, p: usize, was: [i32; 6], mut now: [i32; 6]) -> [i32; 6] {
        if !self.any.named { return now }
        let (mut keep, mut red) = (0u8, false);
        for m in self.bf.iter().filter(|m| m.ctrl == p as u8 && !m.blank) { let r = &self.def(m.card).r; if !r.pool_stays.is_empty() { keep |= mask_of(&r.pool_stays) } red |= r.pool_reddens }
        // --- named6
        if !red && self.has(p as u8, |r| r.pool_fades) { let all: i32 = (0..5).filter(|k| keep >> k & 1 == 0).map(|k| was[k]).sum(); for k in 0..5 { now[k] = if keep >> k & 1 == 1 { was[k] } else { 0 } } now[5] = was[5] + all; return now }
        if red { let all: i32 = was.iter().sum(); let mut k = [0; 6]; k[3] = all; return k }
        for k in 0..5 { if keep >> k & 1 == 1 { now[k] = was[k] } }
        now
    }
    /// The end of p's turn, for the pilot and for a person: lands that make mana which stays are tapped for it (they untap before p needs them again).
    pub(super) fn bank(&mut self, p: u8) {
        if !self.any.named { return }
        let mut keep = 0u8;
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) { let r = &self.def(m.card).r; if !r.pool_stays.is_empty() { keep |= mask_of(&r.pool_stays) } if r.pool_reddens || r.pool_fades { keep |= 63 } }
        let fades = self.has(p, |r| r.pool_fades);
        let keep = keep & if fades || self.has(p, |r| r.pool_reddens) { 63 } else { 31 };
        if keep == 0 { return }
        let red = self.has(p, |r| r.pool_reddens);
        let of: Vec<(usize, u8, i32)> = self.sources(p, None, 0).iter().filter(|s| s.mask & keep != 0 && !s.sac && s.filter.is_none() && self.bf[s.i].types & LAND != 0).map(|s| (s.i, s.mask, s.n)).collect();
        if of.is_empty() { return }
        for (i, mask, n) in of {
            self.bf[i].tapped = true;
            let k = if red { 3 } else if fades { 5 } else { (mask & keep).trailing_zeros() as usize };
            self.pl[p as usize].pool[k] += n;
            self.prick(p, i);
        }
        say!(self, "  {} keeps mana: {}", self.name(p), self.pl[p as usize].pool.iter().sum::<i32>());
        self.refresh();
    }
    /// The lands that stay tapped in p's untap step (Winter Orb).
    pub(super) fn lands_held(&mut self, p: u8) -> Vec<u32> {
        if !self.any.named || !self.bf.iter().any(|m| !m.blank && !m.tapped && self.def(m.card).r.one_land) { return vec![] }
        let open = |g: &Game, i: usize| { let m = &g.bf[i]; m.ctrl == p && m.tapped && m.types & LAND != 0 && m.stun == 0 && !m.exerted };
        let of: Vec<usize> = (0..self.bf.len()).filter(|&i| open(self, i)).collect();
        if of.len() < 2 { return vec![] }
        let worth = |g: &Game, i: usize| { let d = g.def(g.bf[i].card); d.r.mana.iter().map(|a| a.n as f32 + 0.2 * mask_of(&a.c).count_ones() as f32 + if a.c == "any" { 0.8 } else { 0.0 }).fold(0.0, f32::max) + 0.1 * d.engine };
        let best = self.choose_perm(p, "Untap which land?", None, false, |_| of.clone(), |g| of.iter().copied().max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)).then(b.cmp(&a))));
        of.into_iter().filter(|&i| Some(i) != best).map(|i| self.bf[i].id).collect()
    }

    // ---- protection
    /// Permanent i has protection from sources of these types this turn.
    pub(super) fn shut_to(&self, i: usize, types: u8) -> bool { self.any.named && self.named.four.kinds.iter().any(|x| x.0 == self.bf[i].id && x.1 & types != 0) }

    // ---- spells that are answered by a trigger
    /// An opponent's Counterbalance: the top card of its player's library has the same mana value.
    pub(super) fn balanced(&mut self, p: u8, card: CardId, x: i32) -> bool {
        if self.depth > 0 { return false }
        let of: Vec<(u8, CardId)> = self.bf.iter().filter(|m| m.ctrl != p && !m.blank && self.def(m.card).r.balances).map(|m| (m.ctrl, m.card)).collect();
        let mv = self.spell_view(card, p, x, false).mv;
        for (q, by) in of {
            let Some(&top) = self.pl[q as usize].library.last() else { continue };
            let title = self.titled(q, || format!("Reveal the top card of your library? (It counters {} with mana value {mv}.)", self.def(card).name));
            if !self.choose_may(q, &title, Some(by), |_| true) { continue }
            say!(self, "    {} reveals {}", self.def(by).name, self.def(top).name);
            self.pl[q as usize].known_top = true;
            if self.def(top).mv != mv { continue }
            say!(self, "    {} counters {}", self.def(by).name, self.def(card).name);
            (self.countered_by, self.rebuffed, self.delayed) = (Some((q, false)), false, 0);
            return true;
        }
        false
    }
    /// The spell that a creature with `Fx::Stutter` has caught is countered: it goes where countered spells go.
    pub(super) fn stuttered(&mut self, card: CardId, owner: u8) -> bool {
        if !std::mem::take(&mut self.named.four.stutter) { return false }
        self.snatched = None;
        say!(self, "    {} is countered", self.def(card).name);
        // --- named6 (Transcendent Dragon)
        if let Some(me) = self.named.six.takes.take() { self.taken_over(me, card, owner); return true }
        if self.deck(owner).leads(card) { self.go_home(owner, card) } else { self.to_gy(owner, card) }
        true
    }

    pub(super) fn living(&self) -> Vec<u8> { self.by_turn((0..self.pl.len() as u8).filter(|&p| self.pl[p as usize].alive).collect()) }
    /// The players in turn order, me first.
    fn round_from(&self, me: u8) -> Vec<u8> { let n = self.pl.len() as u8; (0..n).map(|k| (me + k) % n).filter(|&p| self.pl[p as usize].alive).collect() }
    pub(super) fn list_names(&self, of: &[CardId]) -> String { of.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", ") }

    pub(super) fn apply_names4(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        let m = me as usize;
        match fx {
            Fx::Truce { counters, draw, theirs } => for q in self.round_from(me) {
                if *counters > 0 {
                    let mine: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0).collect();
                    // (an opponent takes them unless this player is the one it has to attack)
                    let foe = q != me && (self.opps(q).len() < 2 || self.biggest_threat(q) == Some(me));
                    let title = self.titled(q, || format!("Put {counters} +1/+1 counters on which creature?{}", if q == me { "" } else { " Your creatures then can't attack that player" }));
                    let i = self.choose_perm(q, &title, about, true, |_| mine.clone(), |g| if foe { None } else { mine.iter().copied().max_by(|&a, &b| g.creature_value(a).total_cmp(&g.creature_value(b))) });
                    let Some(i) = i else { continue };
                    say!(self, "    {}: {counters} counters on {}", self.name(q), self.def(self.bf[i].card).name);
                    self.add_counters(i, *counters);
                } else if *draw {
                    let foe = q != me && self.opps(q).len() < 2;
                    let title = self.titled(q, || format!("Draw a card?{}", if q == me { "" } else { " You then can't attack that player in your next turn" }));
                    if !self.choose_may(q, &title, about, |g| !foe && g.pl[q as usize].library.len() > 3) { continue }
                    self.draw(q, 1);
                }
                if q != me { say!(self, "    {} leaves {} in peace", self.name(q), self.name(me)); self.named.four.peace.push((q, me, *theirs, self.turn)) }
            },
            Fx::KindShield { f } => {
                let of: Vec<usize> = (0..self.bf.len()).filter(|&i| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id)).collect();
                let i = self.choose_perm(me, "Protection for which #?", about, false, |_| of.clone(), |g| of.iter().copied().max_by(|&a, &b| {
                    // (whoever can attack gets past every creature)
                    let v = |i: usize| g.bf[i].p as f32 * if g.can_attack(&g.bf[i]) { 1.0 } else { 0.1 } + 0.05 * g.creature_value(i);
                    v(a).total_cmp(&v(b))
                }));
                let Some(i) = i.and_then(|i| self.targeted(i, me)) else { self.pl[m].no_target = true; return };
                let k = self.ask_by(me, "Protection from which card type?", about, KINDS.len() - 1, |_, k| Pick::Text(KINDS[k].1.into()), |_| 0);
                let id = self.bf[i].id;
                say!(self, "    {} has protection from {}s this turn", self.def(self.bf[i].card).name, KINDS[k].1.to_lowercase());
                self.named.four.kinds.push((id, KINDS[k].0));
                if KINDS[k].0 == CREATURE { self.bf[i].lend(PRO_CREATURES, true) }
            }
            Fx::Shades { to } => {
                let hues = c.it.colors;
                if hues == 0 { return }
                for id in self.sel_perms(None, to, c) { if let Some(i) = self.idx(id) { self.bf[i].tprot |= hues } }
                say!(self, "    protection from {}", (0..5).filter(|k| hues >> k & 1 == 1).map(|k| HUES[k].to_lowercase()).collect::<Vec<_>>().join(" and "));
            }
            Fx::HueShield { to } => {
                let ids = self.sel_perms(None, to, c);
                let go = |g: &mut Game, k: usize| { for &id in &ids { if let Some(i) = g.idx(id) { g.bf[i].tprot |= 1 << k } } say!(g, "    protection from {}", HUES[k].to_lowercase()); g.refresh() };
                // (from what is about to happen, else the colour of most of the others' creatures)
                let danger = self.src_of.or(self.stack.iter().rev().find(|s| s.ctrl != me).map(|s| (self.def(s.card).colors, 0))).map_or(0, |x| x.0);
                let waits = self.stack.len() > 1;
                let many = |g: &Game, k: usize| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl != me && g.bf[i].types & CREATURE != 0 && g.view(i).colors >> k & 1 == 1).count() as i32 + if danger >> k & 1 == 1 && waits { 100 } else { 0 };
                let k = self.ask_by(me, "Protection from which color?", about, 5, |_, k| Pick::Text(HUES[k].into()), |g| (0..5).max_by_key(|&k| (many(g, k), std::cmp::Reverse(k))).unwrap());
                go(self, k);
            }
            Fx::Stutter { f, draw, other, then, take } => {
                let s = self.stack.last().copied().filter(|s| !self.only_snatch && s.ctrl != me && self.fits(f, &self.spell_view(s.card, s.ctrl, s.x, false), me, c.src.id));
                let Some(s) = s else { return self.run(other, c) };
                self.snatched = Some((c.src.id, false));
                self.named.four.stutter = true;
                if *draw { self.draw(s.ctrl, 1) }
                // --- named6
                self.named.six.takes = take.then_some(me);
                if !then.is_empty() { self.run(then, &mut Ctx { that: s.ctrl, ..Game::again(c) }) }
            }
            Fx::Obliterate => {
                let mut hue = [0u8; 8];
                for q in self.living() {
                    let keep = |g: &Game, k: usize| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.view(i).colors == 1 << k).map(|i| g.perm_value(i)).sum::<f32>();
                    let k = self.ask_by(q, "Which color do you keep? (Permanents of any other color or of several are exiled.)", about, 5, |_, k| Pick::Text(HUES[k].into()), |g| (0..5).max_by(|&a, &b| keep(g, a).total_cmp(&keep(g, b)).then(b.cmp(&a))).unwrap());
                    say!(self, "    {} chooses {}", self.name(q), HUES[k].to_lowercase());
                    hue[q as usize & 7] = 1 << k;
                }
                let of: Vec<u32> = (0..self.bf.len()).filter(|&i| { let k = self.view(i).colors; k != 0 && k != hue[self.bf[i].ctrl as usize & 7] }).map(|i| self.bf[i].id).collect();
                self.leave_together(&of, How::Exile);
            }
            Fx::ExileByVote => {
                let of: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl != me && self.bf[i].types & LAND == 0).collect();
                if of.is_empty() { return }
                let mut votes: Vec<(u32, i32)> = vec![];
                for q in self.round_from(me) {
                    let w = self.weights(q);
                    // (its own last, and what would go anyway is worth no vote more)
                    let v = |g: &Game, i: usize| { let s = g.side(i); if s == q { -g.perm_value(i) } else { (w[s as usize] + 0.15) * g.perm_value(i) } };
                    let Some(i) = self.choose_perm(q, "Vote to exile which #?", about, false, |_| of.clone(), |g| of.iter().copied().max_by(|&a, &b| v(g, a).total_cmp(&v(g, b)))) else { continue };
                    let id = self.bf[i].id;
                    say!(self, "    {} votes for {}", self.name(q), self.def(self.bf[i].card).name);
                    match votes.iter_mut().find(|x| x.0 == id) { Some(x) => x.1 += 1, None => votes.push((id, 1)) }
                }
                let most = votes.iter().map(|x| x.1).max().unwrap_or(0);
                let of: Vec<u32> = votes.into_iter().filter(|x| x.1 == most).map(|x| x.0).collect();
                self.leave_together(&of, How::Exile);
            }
            Fx::Dilemma => {
                let of = self.opps(me);
                // (true: snitch. Whoever stays silent alone takes most, so only what would die of 8 and not of 4 hopes for the others)
                let picks: Vec<(u8, bool)> = of.iter().map(|&q| {
                    let life = self.pl[q as usize].life;
                    (q, self.ask_by(q, "Silence or snitch? (All silent: 4 damage each. All snitch: 8 each. Else 12 to who stays silent.)", about, 2, |_, k| Pick::Text(["Silence", "Snitch"][k].into()), |_| !(5..=8).contains(&life) as usize) == 1)
                }).collect();
                for &(q, s) in &picks { say!(self, "    {}: {}", self.name(q), if s { "snitch" } else { "silence" }) }
                let (all, none) = (picks.iter().all(|x| x.1), picks.iter().all(|x| !x.1));
                for (q, s) in picks { let n = if none { 4 } else if all { 8 } else if s { 0 } else { 12 }; if n > 0 { self.dmg_player(q, n, &c.src, false) } }
            }
            Fx::JoinForces => {
                let mut sum = 0;
                for q in self.round_from(me) {
                    let most = self.mana_available(q).min(60);
                    let all: Vec<i32> = (0..=most).collect();
                    // (the others get as many cards as who pays: only the caster does)
                    let k = self.choose_number(q, "Pay how much? (Each player draws that many cards.)", about, &all, |g| if q == me { (most.min(g.pl[m].library.len() as i32 - 5)).max(0) as usize } else { 0 });
                    let n = all[k];
                    let cost = Cost { g: n as u8, ..Cost::default() };
                    if n > 0 { if !self.can_pay(q, &cost, None, 0) { continue } self.pay(q, &cost, None, 0); sum += n }
                    if n > 0 { say!(self, "    {} pays {n}", self.name(q)) }
                }
                for q in self.living() { self.draw(q, sum) }
            }
            Fx::OneOfEach { n } => {
                let mut seen: Vec<CardId> = (0..*n).map_while(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                say!(self, "    reveals {}", self.list_names(&seen));
                for (kind, word) in KINDS {
                    let of: Vec<CardId> = seen.iter().copied().filter(|&k| if kind == BATTLE || kind == PLANESWALKER { let t = self.def(k).types; t & PLANESWALKER != 0 && is_battle(t) == (kind == BATTLE) } else { self.def(k).types & kind != 0 }).collect();
                    if of.is_empty() { continue }
                    // (a card of two types waits for the type that has nothing else)
                    let v = |g: &Game, k: CardId| g.want(me, k) + 0.01 * g.def(k).mv as f32 - 0.5 * ((g.def(k).types & PERMANENT).count_ones() as f32 - 1.0);
                    let title = self.titled(me, || format!("Take which {}?", word.to_lowercase()));
                    let Some(k) = self.choose_card(me, &title, about, true, &of, |g| (0..of.len()).max_by(|&a, &b| v(g, of[a]).total_cmp(&v(g, of[b])).then(b.cmp(&a)))) else { continue };
                    seen.remove(seen.iter().position(|&x| x == of[k]).unwrap());
                    say!(self, "    {} to hand", self.def(of[k]).name);
                    self.pl[m].hand.push(of[k]);
                }
                self.rng.shuffle(&mut seen);
                self.to_bottom(me, seen);
            }
            Fx::Transmute => {
                let mut mine: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].types & ARTIFACT != 0 && self.sacrificable(i)).collect();
                if mine.is_empty() { return }
                self.before_search(me);
                let from = self.search_from(me);
                let mut of: Vec<CardId> = self.pl[m].library[from..].iter().copied().filter(|&k| self.def(k).types & ARTIFACT != 0).collect();
                of.sort_by_key(|&k| (-self.def(k).mv, k));
                of.dedup();
                mine.sort_by(|&a, &b| self.perm_value(a).total_cmp(&self.perm_value(b)));
                // what is sacrificed for what: the artifact found, less the one given up and the mana paid
                let mana = |g: &Game, i: usize| g.mana_available(me) - g.sources(me, None, 0).iter().filter(|s| s.i == i).map(|s| s.n).sum::<i32>();
                let gain = |g: &Game, i: usize, k: CardId| { let d = g.def(k); let more = d.mv - g.view(i).mv; if more > mana(g, i) { -99.0 } else { g.field_worth4(k) - g.perm_value(i) - 0.3 * more.max(0) as f32 } };
                let best = |g: &Game, i: usize| of.iter().map(|&k| gain(g, i, k)).fold(-99.0, f32::max);
                let Some(i) = self.choose_perm(me, "Sacrifice which artifact?", about, false, |_| mine.clone(), |g| mine.iter().copied().max_by(|&a, &b| best(g, a).total_cmp(&best(g, b)))) else { return };
                let (id, mv) = (self.bf[i].id, self.view(i).mv);
                self.respond_sac(me, &[], &|_| {});
                let Some(i) = self.idx(id) else { return };
                if !self.sacrificed(i) { return }
                let free = |g: &Game, k: CardId| g.def(k).mv - mv;
                let k = self.choose_card(me, "Search for which artifact?", about, true, &of, |g| (0..of.len()).filter(|&k| free(g, of[k]) <= g.mana_available(me)).max_by(|&a, &b| {
                    let v = |k: usize| g.field_worth4(of[k]) - 0.3 * free(g, of[k]).max(0) as f32;
                    v(a).total_cmp(&v(b))
                }));
                if let Some(card) = k.map(|k| of[k]) {
                    let q = &mut self.pl[m].library;
                    q.remove(q.iter().rposition(|&x| x == card).unwrap());
                    let more = self.def(card).mv - mv;
                    let cost = Cost { g: more.max(0) as u8, ..Cost::default() };
                    say!(self, "    finds {}", self.def(card).name);
                    let ok = more <= 0 || self.can_pay(me, &cost, None, 0) && { let title = self.titled(me, || format!("Pay {{{more}}} to put {} onto the battlefield? (Else it goes to the graveyard.)", self.def(card).name)); self.choose_may(me, &title, about, |_| true) };
                    if ok && more > 0 { self.pay(me, &cost, None, 0); }
                    if ok { self.place = Some(Place::Library); self.enter(card, me, me, 0, false, false, None); } else { self.to_gy(me, card) }
                }
                self.shuffle_library(me);
            }
            Fx::Deluge { n } => {
                let ok = |g: &Game, k: CardId| g.def(k).types & (INSTANT | SORCERY) != 0;
                let best = |g: &Game| g.pl.iter().enumerate().flat_map(|(q, x)| x.gy.iter().enumerate().map(move |(k, &c)| (q as u8, k, c))).filter(|x| ok(g, x.2) && g.playable_free(me, x.2)).max_by(|a, b| { let v = |x: &(u8, usize, CardId)| g.def(x.2).r.value.unwrap_or(1.0) + 0.6 * g.def(x.2).mv as f32; v(a).total_cmp(&v(b)) }).map(|x| (x.0, x.1));
                let Some((q, k)) = self.choose_grave(me, "Exile which card and copy it?", about, false, |g, _, k| ok(g, k), best) else { self.pl[m].no_target = true; return };
                let card = self.pl[q as usize].gy.remove(k);
                self.pl[q as usize].gone.push(card);
                self.hoarded(q);
                say!(self, "    exiles {} and copies it", self.def(card).name);
                for _ in 0..*n {
                    if self.over || !self.pl[m].alive { return }
                    if !self.takes_free(me, card) { break }
                    self.cast_free(me, card, me, After::Nowhere, false, false);
                    self.settle();
                }
            }
            Fx::TwoDice { sides } => {
                let mut r = [0; 2];
                for x in &mut r { *x = self.rng.below(*sides as usize) as i32 + 1 }
                say!(self, "    rolls {} and {}", r[0], r[1]);
                let v = self.card_view(self.deck(me).commander, me);
                for x in r { self.emit_n(Ev::Rolled, v, me, x) }
                let src = c.src;
                let go = |g: &mut Game, k: usize| {
                    let of: Vec<u32> = g.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| m.id).collect();
                    for id in of { if let Some(i) = g.idx(id) { g.dmg_perm(i, r[k], &src) } }
                    let t = g.db.index["Treasure"];
                    for _ in 0..r[1 - k] { g.enter(t, me, me, 0, false, false, None); }
                };
                let k = if r[0] == r[1] { 0 } else { self.ask_each(me, "Which result is the damage to each creature? (The other: Treasures.)", about, 2, |_, k| Pick::Text(format!("{} damage, {} Treasures", r[k], r[1 - k])), |g, k| { go(g, k); g.settle() }) };
                go(self, k);
            }
            Fx::Grind { n } => {
                let q = c.that;
                for _ in 0..200 {
                    let had = self.pl[q as usize].library.len().min(*n as usize);
                    let of: Vec<CardId> = self.pl[q as usize].library.iter().rev().take(had).copied().collect();
                    self.mill(q, *n);
                    let hues = |g: &Game, k: CardId| if g.def(k).types & LAND != 0 || g.named.drab { 0 } else { g.def(k).colors };
                    if of.len() < 2 || hues(self, of[0]) & hues(self, of[1]) == 0 { break }
                    say!(self, "    and so once more");
                }
            }
            Fx::Unspell => {
                // (the spell this triggered for goes back to hand; the way of what was cast from a graveyard for flashback is exile)
                self.named.four.returned = true;
            }
            Fx::ReturnAuras => {
                if self.law & JAILED != 0 { return }
                let gy = std::mem::take(&mut self.pl[m].gy);
                let (back, rest): (Vec<CardId>, Vec<CardId>) = gy.into_iter().partition(|&k| self.def(k).r.equip.as_ref().is_some_and(|q| q.aura.is_some()));
                self.pl[m].gy = rest;
                // (all at once: what is there already can be enchanted, and only creatures)
                let there: Vec<u32> = self.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| m.id).collect();
                let mut stay = vec![];
                for card in back {
                    let q = self.def(card).r.equip.as_ref().unwrap();
                    let of: Vec<usize> = there.iter().filter_map(|&id| self.idx(id)).filter(|&j| self.wearable(q, j, me)).collect();
                    if of.is_empty() { stay.push(card); continue }
                    let best = self.pick_aura_target(me, q, 0).filter(|i| of.contains(i)).unwrap_or(of[0]);
                    let title = self.titled(me, || format!("{} on which creature?", self.def(card).name));
                    let Some(j) = self.choose_perm(me, &title, Some(card), false, |_| of.clone(), |_| Some(best)) else { stay.push(card); continue };
                    say!(self, "    returns {}", self.def(card).name);
                    self.place = Some(Place::Graveyard);
                    self.aura_to = Some(self.bf[j].id);
                    self.enter(card, me, me, 0, false, false, None);
                    self.aura_to = None;
                    self.refresh();
                }
                self.pl[m].gy.extend(stay);
            }
            Fx::Voyage { n } => {
                let gy: Vec<CardId> = self.pl[m].gy.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0).collect();
                if gy.is_empty() { return }
                let mut types: Vec<&'static String> = gy.iter().flat_map(|&k| self.def(k).kinds.iter()).collect();
                types.sort();
                types.dedup();
                if types.is_empty() { return }
                let most = if c.x == 1 || self.named.four.foretold.take() == Some(c.src.card) { usize::MAX } else { *n as usize };
                let of = |g: &Game, t: &String| { let mut v: Vec<CardId> = gy.iter().copied().filter(|&k| g.def(k).kinds.contains(t) || g.def(k).kw & CHANGELING != 0).collect(); v.sort_by(|&a, &b| g.field_worth4(b).total_cmp(&g.field_worth4(a)).then(a.cmp(&b))); v };
                let worth = |g: &Game, t: &String| of(g, t).into_iter().take(most).map(|k| g.field_worth4(k)).sum::<f32>();
                let k = self.ask_by(me, "Choose a creature type", about, types.len(), |_, k| Pick::Text(types[k].clone()), |g| (0..types.len()).max_by(|&a, &b| worth(g, types[a]).total_cmp(&worth(g, types[b])).then(b.cmp(&a))).unwrap());
                let all = of(self, types[k]);
                say!(self, "    chooses {}", types[k]);
                let back = if most == usize::MAX { all } else { let hint: Vec<CardId> = all.iter().take(most).copied().collect(); self.choose_cards(me, "Return which creatures?", about, &all, 0, most, |_| hint) };
                let mut new = vec![];
                for card in back {
                    let Some(k) = self.pl[m].gy.iter().position(|&x| x == card) else { continue };
                    self.pl[m].gy.remove(k);
                    self.place = Some(Place::Graveyard);
                    say!(self, "    returns {}", self.def(card).name);
                    new.push(self.enter(card, me, me, 0, false, false, None));
                }
                self.greet(&new);
            }
            Fx::Root { name } => {
                // (it comes back face down: a Forest and nothing else, whatever the card is; its owner has it)
                let (o, card) = (c.it.owner, c.it.real);
                let Some(k) = self.pl[o as usize].gy.iter().rposition(|&x| x == card) else { return };
                self.pl[o as usize].gy.remove(k);
                self.place = Some(Place::Graveyard);
                self.back_of = Some(card);
                let new = self.db.index[name];
                say!(self, "    {} returns face down as a Forest", self.def(card).name);
                self.enter(new, o, o, 0, false, false, None);
                self.back_of = None;
            }
            Fx::Scion { n } => {
                let n = self.num(n, c).max(0);
                let mut seen: Vec<CardId> = (0..n).map_while(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                let mana = self.mana_available(me);
                let lands = self.pl[m].land_drops > 0;
                let v = |g: &Game, k: CardId| { let d = g.def(k); if d.types & LAND != 0 { if lands { 2.0 } else { -1.0 } } else if d.mv > mana || !g.may_cast(me, k, Some(Place::Exile)) { -1.0 } else { g.want(me, k) + 0.2 * d.mv as f32 } };
                let Some(k) = self.choose_card(me, "Exile which card? (You may play it this turn.)", about, false, &seen, |g| (0..seen.len()).max_by(|&a, &b| v(g, seen[a]).total_cmp(&v(g, seen[b])).then(b.cmp(&a)))) else { return };
                let card = seen.remove(k);
                say!(self, "    exiles {} (playable)", self.def(card).name);
                self.pl[m].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: me, any: false, by: 0 });
                self.rng.shuffle(&mut seen);
                self.to_bottom(me, seen);
            }
            Fx::PassRight => {
                let n = self.pl.len() as u8;
                let Some(q) = (1..n).map(|k| (me + n - k) % n).find(|&q| self.pl[q as usize].alive && q != me) else { return };
                let Some(i) = self.idx(c.src.id) else { return };
                self.take_control(i, q);
            }
            Fx::HandOverSelf => {
                // (for the pilot: whoever makes least of it)
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.veiled(q)).collect();
                let w = self.weights(me);
                let Some(q) = self.choose_player(me, "Which opponent gains control of it?", about, &of, |_| of.iter().copied().min_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize]))) else { self.pl[m].no_target = true; return };
                let Some(i) = self.idx(c.src.id) else { return };
                self.take_control(i, q);
                self.done = 1;
            }
            Fx::Arise { name, tapped, charge } => {
                // (a clone has no other side; what has gone elsewhere in the meantime isn't found)
                if c.src.real != c.src.card || c.src.token { return }
                let (card, o) = (c.src.card, c.src.owner);
                let Some(k) = self.pl[o as usize].gy.iter().rposition(|&x| x == card) else { return };
                self.pl[o as usize].gy.remove(k);
                self.pl[o as usize].rests = false;
                say!(self, "    {} returns as {name}", self.def(card).name);
                self.place = Some(Place::Graveyard);
                self.back_of = Some(card);
                let id = self.enter(self.db.index[name], o, o, 0, *tapped, false, None);
                self.back_of = None;
                if let Some(i) = self.idx(id) { self.bf[i].charge += charge }
            }
            Fx::CopyCommon => {
                let (card, x) = (c.it.card, c.n);
                if self.def(card).types & PERMANENT == 0 { return self.copy_spell(me, card, x) }
                if self.bf.iter().filter(|m| m.ctrl == me).count() >= 150 { return }
                say!(self, "    {} copies {}: a token that isn't legendary", self.name(me), self.def(card).name);
                (self.garb, self.token_copy) = (Some(Box::new(events::Garb { common: true, ..Default::default() })), Some(None));
                self.enter(card, me, me, x, false, false, None);
            }
            Fx::FreeIt => {
                let (card, o) = (c.it.real, c.it.owner);
                let Some(k) = self.pl[o as usize].gone.iter().rposition(|&x| x == card) else { return };
                if !self.takes_free(me, card) { return }
                self.pl[o as usize].gone.remove(k);
                self.cast_free(me, card, o, After::Graveyard, false, false);
            }
            Fx::LandCombat => {
                say!(self, "    an additional combat phase, for land creatures");
                if self.phase == Phase::Combat { self.extra_combat += 1 } else { self.more.insert(0, Phase::Combat) }
                self.named.four.land_waits += 1;
            }
            Fx::Vanguard | Fx::Stray => {
                let by = if matches!(fx, Fx::Vanguard) { self.named.four.tokens |= 1 << me; VANGUARD } else { self.named.four.gave |= 1 << me; STRAYED | c.src.id };
                let Some(card) = self.pop_top(me) else { return };
                say!(self, "    exiles {} (playable in turns like this)", self.def(card).name);
                self.pl[m].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: me, any: false, by });
                self.hoarded(me);
            }
            Fx::StealSpells { n } => {
                let (n, q) = (self.num(n, c), c.that);
                for _ in 0..n {
                    let Some(card) = self.pop_top(q) else { break };
                    let land = self.def(card).types & LAND != 0;
                    say!(self, "    exiles {} of {}{}", self.def(card).name, self.name(q), if land { "" } else { " (castable)" });
                    if land { self.pl[q as usize].gone.push(card); continue }
                    self.pl[m].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: q, any: true, by: 0 });
                }
                self.hoarded(q);
            }
            Fx::OpenTop { n, f } => {
                for _ in 0..*n {
                    let Some(card) = self.pop_top(me) else { break };
                    let ok = self.fits(f, &self.card_view(card, me), me, 0);
                    say!(self, "    exiles {}{}", self.def(card).name, if ok { " (castable for nothing)" } else { "" });
                    if ok { self.pl[m].exile.push(Playable { card, until: self.turn, burn: 0, free: true, owner: me, any: false, by: 0 }) } else { self.pl[m].gone.push(card) }
                }
                self.hoarded(me);
            }
            Fx::Poach { f } => {
                let ok = |g: &Game, q: u8, k: CardId| q != me && g.fits(f, &g.card_view(k, q), me, 0);
                let mana = self.mana_available(me);
                let best = |g: &Game| (0..g.pl.len() as u8).filter(|&q| q != me).flat_map(|q| g.pl[q as usize].gy.iter().enumerate().map(move |(k, &c)| (q, k, c))).filter(|x| ok(g, x.0, x.2)).max_by(|a, b| {
                    let v = |x: &(u8, usize, CardId)| { let d = g.def(x.2); g.want(me, x.2) + 0.1 * d.mv as f32 - if d.mv > mana || d.hold { 20.0 } else { 0.0 } };
                    v(a).total_cmp(&v(b)).then((b.0, b.1).cmp(&(a.0, a.1)))
                }).map(|x| (x.0, x.1));
                let Some((q, k)) = self.choose_grave(me, "Exile which card? (You may cast it this turn.)", about, false, ok, best) else { self.pl[m].no_target = true; return };
                let card = self.pl[q as usize].gy.remove(k);
                say!(self, "    exiles {} of {} (castable)", self.def(card).name, self.name(q));
                self.hoarded(q);
                self.pl[m].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: q, any: true, by: POACHED });
                self.crime(me);
            }
            Fx::CourtTop => {
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.veiled(q) && !self.pl[q as usize].library.is_empty()).collect();
                let w = self.weights(me);
                if let Some(q) = self.choose_player(me, "Exile the top card of whose library?", about, &of, |_| of.iter().copied().max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize]))) {
                    if let Some(card) = self.pop_top(q) {
                        say!(self, "    exiles {} of {} (playable)", self.def(card).name, self.name(q));
                        self.pl[m].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q, any: true, by: 0 });
                        self.named.four.court.push((c.src.id, card, q));
                        self.hoarded(q);
                    }
                }
                if self.monarch != Some(me) { return }
                // (one of all that this has exiled and that is still there)
                let mut mine: Vec<(CardId, u8)> = self.named.four.court.iter().filter(|x| x.0 == c.src.id && self.pl[m].exile.iter().any(|e| e.card == x.1 && e.owner == x.2)).map(|x| (x.1, x.2)).collect();
                mine.sort();
                mine.dedup();
                mine.retain(|x| self.def(x.0).types & LAND == 0);
                let was = mine.clone();
                // (it leaves the list before it is cast, so that no trial sees it twice)
                let had: Vec<Playable> = self.pl[m].exile.clone();
                self.pl[m].exile.retain(|e| !was.iter().any(|x| x.0 == e.card && x.1 == e.owner));
                let done = self.cast_one(me, &mut mine, 99, After::Graveyard);
                let gone = was.iter().find(|x| !mine.contains(x)).copied().filter(|_| done);
                let mut skip = gone;
                for e in had {
                    if !was.iter().any(|x| x.0 == e.card && x.1 == e.owner) { continue }
                    if skip.is_some_and(|x| x.0 == e.card && x.1 == e.owner) { skip = None; continue }
                    self.pl[m].exile.push(e);
                }
                if let Some(x) = gone { if let Some(k) = self.named.four.court.iter().position(|y| y.0 == c.src.id && y.1 == x.0 && y.2 == x.1) { self.named.four.court.remove(k); } }
            }
            Fx::Hex => {
                let q = c.that;
                let n = self.rng.below(6) as i32 + 1;
                say!(self, "    rolls {n}");
                let v = self.card_view(self.deck(me).commander, me);
                self.emit_n(Ev::Rolled, v, me, n);
                self.dmg_player(q, n, &c.src, false);
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&x| x != q).collect();
                if of.is_empty() { return }
                let new = of[self.rng.below(of.len())];
                if let Some(i) = self.idx(c.src.id) { self.bf[i].mark = Some(new); say!(self, "    {} now curses {}", self.def(c.src.card).name, self.name(new)) }
            }
            Fx::LoseCounters => for q in self.opps(me) { let q = &mut self.pl[q as usize]; (q.poison, q.energy, q.experience, q.rad) = (0, 0, 0, 0) },
            Fx::Blooded => self.named.four.blooded.push((c.it.id, c.src.id)),
            Fx::BloodPrep => if self.phase == Phase::Combat && self.named.four.blooded.contains(&(c.it.id, c.src.id)) {
                if let Some(i) = self.idx(c.src.id) { if !self.bf[i].ready { self.bf[i].ready = true; say!(self, "    {} is prepared", self.def(self.bf[i].card).name) } }
            },
            Fx::CastCopyX { name } => {
                let Some(i) = self.idx(c.src.id).filter(|&i| self.bf[i].ready) else { return };
                self.bf[i].ready = false;
                let card = self.db.index[name];
                self.copy_spell(me, card, c.x);
            }
            Fx::Mimic { name } => {
                let (id, t) = (c.src.id, c.it.id);
                if id == t || self.idx(id).is_none() { return }
                let Some(j) = self.idx(t) else { return };
                let (card, imprint, also) = (self.bf[j].card, self.bf[j].imprint, self.db.index[name]);
                let go = |g: &mut Game| {
                    g.becomes(id, card, true, imprint, false);
                    if let Some(i) = g.idx(id) { g.bf[i].also = Some(also) }
                    g.refresh();
                };
                let title = self.titled(me, || format!("Become a copy of {}?", self.def(card).name));
                // (worth it if the copy is stronger than what it is now; it keeps this ability)
                let better = |g: &Game| { let v = |x: u32| g.idx(x).map_or(0.0, |i| g.creature_value(i)); v(t) > v(id) + 0.5 };
                if self.choose_may(me, &title, about, better) { go(self) }
            }
            Fx::Handy => {
                let id = c.it.id;
                if self.idx(id).is_none() { return }
                self.named.four.handy.push(id);
                static GOES: std::sync::LazyLock<Vec<Fx>> = std::sync::LazyLock::new(|| vec![Fx::Later { at: crate::db::Soon::Upkeep, fx: vec![Fx::Remove { how: How::Sacrifice, to: Sel::It }] }]);
                self.run(&GOES, c);
            }
            Fx::Nemesis => {
                // (any other target; a player who is dealt it never gains life again)
                let n = c.n;
                if n <= 0 { return }
                c.used.push(c.src.id);
                match self.aim_damage(&Sel::AnyTarget, n, false, c) {
                    Some(crate::pilot::Target::Player(q)) => if self.hit_player(q, n, &c.src, false) > 0 && self.pl[q as usize].alive {
                        let card = self.db.index["Rule of Screaming Nemesis"];
                        if !self.pl[q as usize].rules.iter().any(|r| r.card == card) {
                            say!(self, "    {} can't gain life for the rest of the game", self.name(q));
                            self.pl[q as usize].rules.push(lasting::Rule { card, id: 0, until: Till::Ever, made: self.turn, whose: None });
                        }
                    },
                    Some(crate::pilot::Target::Perm(i)) => self.dmg_perm(i, n, &c.src),
                    None => {}
                }
            }
            Fx::Raid => {
                let mut cards: Vec<(CardId, u8)> = vec![];
                for q in self.opps(me) {
                    if self.pl[q as usize].gy.is_empty() { continue }
                    let k = self.rng.below(self.pl[q as usize].gy.len());
                    let card = self.pl[q as usize].gy.remove(k);
                    say!(self, "    exiles {} of {}", self.def(card).name, self.name(q));
                    cards.push((card, q));
                    self.hoarded(q);
                }
                let mut owed = vec![];
                let had = cards.clone();
                loop {
                    if self.over || !self.pl[m].alive { break }
                    let was = cards.clone();
                    if !self.cast_one(me, &mut cards, 99, After::Graveyard) { break }
                    if let Some(x) = was.iter().find(|x| !cards.contains(x)) { owed.push(*x) }
                    self.settle();
                }
                for (k, q) in cards { self.pl[q as usize].gone.push(k) }
                let _ = had;
                for (k, q) in owed { let n = self.def(k).mv; if n > 0 && self.pl[q as usize].alive { say!(self, "    {} loses {n} life", self.name(q)); self.lose_life(q, n) } }
            }
            _ => {}
        }
        let _ = (or_none, yes_no);
    }
    /// What this card is worth to a pilot once it is on the battlefield.
    pub(super) fn field_worth4(&self, k: CardId) -> f32 { let d = self.def(k); d.engine + if d.types & CREATURE != 0 { d.p as f32 + 0.4 * d.t as f32 } else { 0.0 } + 0.1 * d.mv as f32 }
    /// The toxic that other permanents give it.
    pub(super) fn lent_toxic(&self, i: usize) -> i32 {
        if !self.any.named { return 0 }
        self.bf.iter().filter(|m| !m.blank).filter_map(|m| self.def(m.card).r.lend_toxic.as_ref().filter(|x| self.fits_at(&x.0, i, m.ctrl, m.id)).map(|x| x.1)).sum()
    }
}

#[cfg(test)]
impl Game {
    pub fn aim_for_test(&mut self, id: u32) { self.aim_at.set(id) }
    pub fn untapped_lands_of(&self, p: u8) -> usize { self.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0 && !m.tapped).count() }
}
#[cfg(test)]
impl Game { pub fn peace_for_test(&mut self, q: u8, p: u8) { let until = self.turn + 1; self.named.four.peace.push((q, p, true, until)) } }
