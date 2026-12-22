//! Game state and rules: mana, casting, triggers, effects, combat, turns. Decisions live in pilot.rs.
//!
//! Simplifications (README, "What the engine leaves out"): no real stack (a spell resolves after each opponent had
//! one chance to counter it; triggers resolve in order), targets are picked on resolution.
use crate::db::*;

#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

#[derive(Clone)]
pub struct Perm {
    pub id: u32,
    pub card: CardId,
    pub owner: u8,
    pub ctrl: u8,
    pub tapped: bool,
    pub sick: bool,
    pub counters: i32,
    pub charge: i32,
    pub dmg: i32,
    pub deathtouched: bool,
    pub attached: u32,
    pub attacking: Option<u8>,
    pub attacked: bool,
    pub myriad: bool,
    pub hidden: Option<CardId>,
    /// Cursed Mirror: the real card, back at end of turn
    pub orig: Option<CardId>,
    // until end of turn
    pub tp: i32,
    pub tt: i32,
    pub tkw: u32,
    pub tbase: Option<[i32; 2]>,
    pub tsub: u128,
    // derived (refresh)
    pub p: i32,
    pub t: i32,
    pub kw: u32,
    pub subs: u128,
}

/// What filters and triggers see of a card or permanent; a snapshot outlives the permanent.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub id: u32,
    pub card: CardId,
    pub ctrl: u8,
    pub types: u8,
    pub subs: u128,
    pub kw: u32,
    pub colors: u8,
    pub p: i32,
    pub t: i32,
    pub mv: i32,
    pub token: bool,
    pub tapped: bool,
    pub attacking: bool,
    pub counters: i32,
    pub commander: bool,
}

#[derive(Clone)]
pub struct Playable {
    pub card: CardId,
    /// playable while `turn <= until`
    pub until: u32,
    pub burn: i32,
}

#[derive(Clone)]
pub struct Player {
    pub deck: u8,
    pub alive: bool,
    pub life: i32,
    pub hand: Vec<CardId>,
    pub library: Vec<CardId>, // top = end
    pub gy: Vec<CardId>,
    pub exile: Vec<Playable>,
    pub pool: [i32; 6],
    pub land_drops: i32,
    pub cmd_zone: bool,
    pub tax: i32,
    pub cmd_dmg: [i32; 4],
    pub dmg_turn: i32,
    pub entered: i32,
    pub gy_cards: bool,
    pub out_turn: u32,
    /// the pilot looks at one card at a time (for comparison)
    pub greedy: bool,
}

#[derive(Clone)]
struct Pending {
    src: View,
    ctrl: u8,
    idx: u8,
    it: View,
    that: u8,
}

pub struct Ctx {
    pub ctrl: u8,
    pub src: View,
    pub it: View,
    pub that: u8,
    pub x: i32,
    pub used: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    Hand(usize),
    Cmd,
    Exile(usize),
    Top,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Pass,
    Land(From),
    /// x, or the first chapter of a read-ahead Saga
    Cast(From, i32),
    Ability(u32, u8),
    Equip(u32, u32),
    Cycle(usize),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Main1,
    Combat,
    Main2,
}

/// Counted for the reports.
#[derive(Clone, Default)]
pub struct Stats {
    pub mana_spent: [i32; 4],
    pub cards_drawn: [i32; 4],
    pub dmg_dealt: [i32; 4],
    pub cmd_cast: [u32; 4], // turn first cast
}

pub struct Settings {
    /// how much more a strong opponent's resources count than a weak one's (0: all alike)
    pub focus: f32,
    pub max_turns: u32,
}

#[derive(Clone)]
pub struct Game {
    pub db: &'static Db,
    pub set: &'static Settings,
    pub rng: Rng,
    pub pl: Vec<Player>,
    pub bf: Vec<Perm>,
    pub turn: u32, // counts every player's turn
    pub active: u8,
    pub phase: Phase,
    pub monarch: Option<u8>,
    pub extra_combat: i32,
    pub next_id: u32,
    pub depth: u8,
    /// copies: the library order and opponents' hands aren't known, so cards are drawn at random
    pub hidden: bool,
    queue: Vec<Pending>,
    pub log: Option<Vec<String>>,
    pub stats: Stats,
    pub mc: Option<crate::pilot::Mc>,
    pub over: bool,
    /// Monte Carlo passed in the second main phase: nothing more this turn
    pub passed: bool,
}

#[macro_export]
macro_rules! say { ($g:expr, $($a:tt)*) => { if $g.log.is_some() { let s = format!($($a)*); $g.log.as_mut().unwrap().push(s); } } }

pub fn matches(f: &Filter, v: &View, me: u8, me_id: u32, tribe: u128) -> bool {
    f.0.is_empty() || f.0.iter().any(|f| {
        (f.types == 0 || f.types & v.types == f.types)
            && f.not_types & v.types == 0
            && (f.sub == 0 || f.sub & v.subs != 0)
            && f.not_sub & v.subs == 0
            && f.kw & v.kw == f.kw
            && f.not_kw & v.kw == 0
            && match f.who { Who::Any => true, Who::You => v.ctrl == me, Who::Opp => v.ctrl != me }
            && !(f.other && v.id == me_id)
            && f.token.map_or(true, |t| t == v.token)
            && f.tapped.map_or(true, |t| t == v.tapped)
            && (!f.attacking || v.attacking)
            && (!f.commander || v.commander)
            && (!f.tribe || tribe & v.subs != 0)
            && (!f.counters || v.counters > 0)
            && (f.colors == 0 || f.colors & v.colors != 0)
            && (!f.colorless || v.colors == 0)
            && (f.pow.0..=f.pow.1).contains(&v.p)
            && (f.tough.0..=f.tough.1).contains(&v.t)
            && (f.mv.0..=f.mv.1).contains(&v.mv)
    })
}

struct Source {
    i: usize,
    mask: u8,
    n: i32,
    sac: bool,
    creature: bool,
    haste: bool,
}

impl Game {
    pub fn new(db: &'static Db, set: &'static Settings, decks: &[usize], seed: u64) -> Game {
        let mut rng = Rng(seed.wrapping_mul(0x2545F4914F6CDD1D) ^ 0xA5A5);
        let pl = decks.iter().map(|&d| {
            let dk = &db.decks[d];
            let mut library = dk.cards.clone();
            rng.shuffle(&mut library);
            Player {
                deck: d as u8, alive: true, life: 40, hand: vec![], library, gy: vec![], exile: vec![], pool: [0; 6],
                land_drops: 0, cmd_zone: true, tax: 0, cmd_dmg: [0; 4], dmg_turn: 0, entered: 0,
                gy_cards: dk.cards.iter().any(|&c| db.cards[c as usize].gy), out_turn: 0, greedy: false,
            }
        }).collect();
        Game {
            db, set, rng, pl, bf: vec![], turn: 0, active: 0, phase: Phase::Main1, monarch: None, extra_combat: 0,
            next_id: 1, depth: 0, hidden: false, queue: vec![], log: None, stats: Stats::default(), mc: None, over: false, passed: false,
        }
    }
    /// A copy without the log.
    pub fn shallow(&self) -> Game {
        Game {
            db: self.db, set: self.set, rng: self.rng.clone(), pl: self.pl.clone(), bf: self.bf.clone(), turn: self.turn,
            active: self.active, phase: self.phase, monarch: self.monarch, extra_combat: self.extra_combat, next_id: self.next_id,
            depth: self.depth, hidden: self.hidden, queue: self.queue.clone(), log: None, stats: self.stats.clone(), mc: self.mc,
            over: self.over, passed: self.passed,
        }
    }
    pub fn def(&self, c: CardId) -> &'static Card {
        &self.db.cards[c as usize]
    }
    pub fn name(&self, p: u8) -> String {
        format!("P{} {}", p + 1, self.db.decks[self.pl[p as usize].deck as usize].slug)
    }
    pub fn deck(&self, p: u8) -> &'static Deck {
        &self.db.decks[self.pl[p as usize].deck as usize]
    }
    pub fn opps(&self, p: u8) -> Vec<u8> {
        // in turn order after p
        let n = self.pl.len() as u8;
        (1..n).map(|k| (p + k) % n).filter(|&q| self.pl[q as usize].alive).collect()
    }
    pub fn view(&self, i: usize) -> View {
        let m = &self.bf[i];
        let d = self.def(m.card);
        View { id: m.id, card: m.card, ctrl: m.ctrl, types: d.types, subs: m.subs, kw: m.kw, colors: d.colors, p: m.p,
               t: m.t, mv: d.mv, token: d.token || m.myriad, tapped: m.tapped, attacking: m.attacking.is_some(),
               counters: m.counters, commander: self.is_commander(m) }
    }
    pub fn card_view(&self, c: CardId, p: u8) -> View {
        let d = self.def(c);
        View { id: 0, card: c, ctrl: p, types: d.types, subs: d.subs, kw: d.kw, colors: d.colors, p: d.p, t: d.t,
               mv: d.mv, token: false, tapped: false, attacking: false, counters: 0, commander: self.deck(p).commander == c }
    }
    pub fn is_commander(&self, m: &Perm) -> bool {
        !m.myriad && m.orig.is_none() && self.deck(m.owner).commander == m.card
    }
    pub fn idx(&self, id: u32) -> Option<usize> {
        self.bf.iter().position(|m| m.id == id)
    }
    pub fn fits(&self, f: &Filter, v: &View, me: u8, me_id: u32) -> bool {
        matches(f, v, me, me_id, self.deck(me).tribe)
    }
    pub fn count(&self, f: &Filter, me: u8, me_id: u32) -> i32 {
        (0..self.bf.len()).filter(|&i| self.fits(f, &self.view(i), me, me_id)).count() as i32
    }

    // ---- numbers and conditions
    pub fn num(&self, n: &Num, c: &Ctx) -> i32 {
        match n {
            Num::Lit(k) => *k,
            Num::X => c.x,
            Num::Count(f) => self.count(f, c.ctrl, c.src.id),
            Num::GyCount(f) => self.pl[c.ctrl as usize].gy.iter().filter(|&&k| self.fits(f, &self.card_view(k, c.ctrl), c.ctrl, 0)).count() as i32,
            Num::MaxPower => self.bf.iter().filter(|m| m.ctrl == c.ctrl && self.def(m.card).types & CREATURE != 0).map(|m| m.p).max().unwrap_or(0).max(0),
            Num::ItPower => self.idx(c.it.id).map_or(c.it.p, |i| self.bf[i].p).max(0),
            Num::ItTough => self.idx(c.it.id).map_or(c.it.t, |i| self.bf[i].t).max(0),
            Num::SrcPower => self.idx(c.src.id).map_or(c.src.p, |i| self.bf[i].p).max(0),
            Num::OppTappedLands => self.bf.iter().filter(|m| m.ctrl != c.ctrl && m.tapped && self.def(m.card).types & LAND != 0).count() as i32,
            Num::Life => self.pl[c.ctrl as usize].life,
            Num::Hand => self.pl[c.ctrl as usize].hand.len() as i32,
            Num::AttackPower => self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.attacking.is_some()).map(|m| m.p).sum(),
            Num::Half(k) => self.num(k, c) / 2,
        }
    }
    pub fn cond(&self, k: &Cond, c: &Ctx) -> bool {
        let me = c.ctrl;
        match k {
            Cond::Ge(n, k) => self.num(n, c) >= *k,
            Cond::Le(n, k) => self.num(n, c) <= *k,
            Cond::Monarch => self.monarch == Some(me),
            Cond::Commander => self.bf.iter().any(|m| m.ctrl == me && m.owner == me && self.is_commander(m)),
            Cond::Celebration => self.pl[me as usize].entered >= 2,
            Cond::Behold(f) => self.count(f, me, c.src.id) > 0
                || self.pl[me as usize].hand.iter().any(|&h| self.fits(f, &self.card_view(h, me), me, 0)),
            Cond::MostLife => self.most_life(c.that),
            Cond::FirstAttack => self.most_life(c.that) && self.idx(c.src.id).map_or(false, |i| !self.bf[i].attacked),
            Cond::OppDamaged(n) => (0..self.pl.len()).any(|q| q as u8 != me && self.pl[q].dmg_turn >= *n),
        }
    }
    fn most_life(&self, q: u8) -> bool {
        let l = self.pl[q as usize].life;
        self.pl.iter().all(|p| !p.alive || p.life <= l)
    }
    pub fn ctx(&self, ctrl: u8, src: View) -> Ctx {
        Ctx { ctrl, src, it: src, that: ctrl, x: 0, used: vec![] }
    }

    // ---- derived characteristics
    pub fn refresh(&mut self) {
        let mut statics: Vec<(u8, u32, &'static Static)> = vec![];
        for i in 0..self.bf.len() {
            let (card, ctrl, id) = (self.bf[i].card, self.bf[i].ctrl, self.bf[i].id);
            let d = self.def(card);
            let m = &self.bf[i];
            let (mut base, mut subs, mut kw) = (m.tbase.unwrap_or([d.p, d.t]), d.subs | m.tsub, d.kw | m.tkw);
            let (mut p, mut t) = (m.counters + m.tp, m.counters + m.tt);
            for s in &d.r.stat {
                if s.zone != Zone::Battlefield { continue }
                if let Some(k) = &s.cond {
                    let v = self.view(i);
                    if !self.cond(k, &self.ctx(ctrl, v)) { continue }
                }
                if s.f.is_some() {
                    statics.push((ctrl, id, s));
                } else {
                    p += s.p;
                    t += s.t;
                    kw |= s.kw.0;
                    if let Some(b) = s.base { base = b }
                    if !s.sub.is_empty() { subs |= sub_bit(&s.sub) }
                }
            }
            let m = &mut self.bf[i];
            m.p = base[0] + p;
            m.t = base[1] + t;
            m.kw = kw;
            m.subs = subs;
        }
        for q in 0..self.pl.len() {
            if !self.pl[q].gy_cards || !self.pl[q].alive { continue }
            for k in 0..self.pl[q].gy.len() {
                let c = self.pl[q].gy[k];
                for s in &self.def(c).r.stat {
                    let v = self.card_view(c, q as u8);
                    if s.zone == Zone::Graveyard && s.cond.as_ref().map_or(true, |k| self.cond(k, &self.ctx(q as u8, v))) {
                        statics.push((q as u8, 0, s));
                    }
                }
            }
        }
        for (ctrl, id, s) in statics {
            for i in 0..self.bf.len() {
                if self.def(self.bf[i].card).types & CREATURE != 0 && self.fits(s.f.as_ref().unwrap(), &self.view(i), ctrl, id) {
                    self.bf[i].p += s.p;
                    self.bf[i].t += s.t;
                    self.bf[i].kw |= s.kw.0;
                }
            }
        }
        for i in 0..self.bf.len() {
            let Some(e) = &self.def(self.bf[i].card).r.equip else { continue };
            match self.idx(self.bf[i].attached) {
                Some(j) if self.bf[j].ctrl == self.bf[i].ctrl => {
                    self.bf[j].p += e.p;
                    self.bf[j].t += e.t;
                    self.bf[j].kw |= e.kw.0;
                }
                _ => self.bf[i].attached = 0,
            }
        }
    }

    // ---- mana
    /// `spell`: what the mana is for (None: abilities).
    fn sources(&self, p: u8, spell: Option<&View>, skip: u32) -> Vec<Source> {
        let mut out = vec![];
        let id_mask = self.deck(p).colors;
        for (i, m) in self.bf.iter().enumerate() {
            if m.ctrl != p || m.tapped || m.id == skip { continue }
            let d = self.def(m.card);
            if d.r.mana.is_empty() { continue }
            let creature = d.types & CREATURE != 0;
            if creature && m.sick && m.kw & HASTE == 0 { continue }
            let (mut mask, mut n, mut sac, mut haste) = (0u8, 0, false, false);
            for a in &d.r.mana {
                if let Some(f) = &a.only {
                    if !spell.map_or(false, |v| self.fits(f, v, p, 0)) { continue }
                }
                if let Some(k) = &a.cond {
                    if !self.cond(k, &self.ctx(p, self.view(i))) { continue }
                }
                mask |= match a.c.as_str() {
                    "any" => id_mask,
                    "C" => 32,
                    c => 1 << COLORS.iter().position(|x| c.starts_with(*x)).unwrap(),
                };
                n = n.max(a.n);
                sac = a.sac;
                haste |= a.haste.as_ref().map_or(false, |f| spell.map_or(false, |v| self.fits(f, v, p, 0)));
            }
            if mask != 0 { out.push(Source { i, mask, n, sac, creature, haste }) }
        }
        out
    }
    pub fn mana_available(&self, p: u8) -> i32 {
        self.sources(p, None, 0).iter().map(|s| s.n).sum::<i32>() + self.pl[p as usize].pool.iter().sum::<i32>()
    }
    /// Which sources pay `cost`, and the pool afterwards.
    fn plan(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> Option<(Vec<usize>, [i32; 6], bool)> {
        let mut src = self.sources(p, spell, skip);
        let mut pool = self.pl[p as usize].pool;
        if src.iter().map(|s| s.n).sum::<i32>() + pool.iter().sum::<i32>() < cost.mv() { return None }
        // colourless first, lands before creatures, Treasures last
        src.sort_by_key(|s| (s.sac, s.mask & 31 != 0 && s.mask.count_ones() > 1, s.creature, s.n, !s.haste));
        let mut used = vec![];
        let mut haste = false;
        for c in 0..5 {
            for _ in 0..cost.c[c] {
                if pool[c] > 0 {
                    pool[c] -= 1;
                    continue;
                }
                let k = src.iter().position(|s| s.mask >> c & 1 == 1)?;
                let s = src.remove(k);
                pool[c] += s.n - 1;
                haste |= s.haste;
                used.push(s.i);
            }
        }
        let mut g = cost.g as i32;
        for c in [5, 0, 1, 2, 3, 4] {
            let k = pool[c].min(g);
            pool[c] -= k;
            g -= k;
        }
        src.sort_by_key(|s| (s.sac, s.mask & 31 != 0, s.creature, -s.n, !s.haste));
        for s in src {
            if g <= 0 { break }
            haste |= s.haste;
            used.push(s.i);
            let c = if s.mask & 31 == 0 { 5 } else { s.mask.trailing_zeros() as usize };
            pool[c] += (s.n - g).max(0);
            g -= s.n;
        }
        (g <= 0).then_some((used, pool, haste))
    }
    pub fn can_pay(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> bool {
        self.plan(p, cost, spell, skip).is_some()
    }
    /// Pays (panics if it can't); true if the spell gains haste from the mana.
    fn pay(&mut self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> bool {
        let (used, pool, haste) = self.plan(p, cost, spell, skip).expect("pay: checked by can_pay");
        self.stats.mana_spent[p as usize] += cost.mv();
        self.pl[p as usize].pool = pool;
        let mut gone = vec![];
        for i in used {
            self.bf[i].tapped = true;
            if self.def(self.bf[i].card).r.mana.iter().any(|a| a.sac) { gone.push(self.bf[i].id) }
        }
        self.bf.retain(|m| !gone.contains(&m.id));
        haste
    }
    pub fn from_card(&self, p: u8, f: From) -> Option<CardId> {
        let q = &self.pl[p as usize];
        match f {
            From::Hand(i) => q.hand.get(i).copied(),
            From::Cmd => q.cmd_zone.then(|| self.deck(p).commander),
            From::Exile(i) => q.exile.get(i).filter(|e| e.until >= self.turn).map(|e| e.card),
            From::Top => q.library.last().copied(),
        }
    }
    pub fn spell_cost(&self, p: u8, card: CardId, from: From, x: i32) -> Cost {
        let d = self.def(card);
        let v = self.card_view(card, p);
        let mut cost = d.cost;
        let mut g = cost.g as i32 + cost.x as i32 * x;
        if from == From::Cmd { g += self.pl[p as usize].tax }
        for m in &self.bf {
            if m.ctrl != p { continue }
            if let Some(l) = &self.def(m.card).r.less {
                if self.fits(&l.f, &v, p, m.id) { g -= l.n }
            }
        }
        if let Some(n) = &d.r.less_self { g -= self.num(n, &self.ctx(p, v)) }
        cost.g = g.clamp(0, 200) as u8;
        cost.x = 0;
        cost
    }
    /// The largest X payable.
    pub fn max_x(&self, p: u8, card: CardId, from: From) -> i32 {
        let v = self.card_view(card, p);
        let mut x = 0;
        while x < 60 && self.can_pay(p, &self.spell_cost(p, card, from, x + 1), Some(&v), 0) { x += 1 }
        x
    }

    // ---- zones
    fn pop_top(&mut self, p: u8) -> Option<CardId> {
        let n = self.pl[p as usize].library.len();
        if n == 0 { return None }
        if self.hidden {
            let k = self.rng.below(n);
            self.pl[p as usize].library.swap(k, n - 1);
        }
        self.pl[p as usize].library.pop()
    }
    fn to_bottom(&mut self, p: u8, mut cards: Vec<CardId>) {
        self.rng.shuffle(&mut cards);
        cards.append(&mut self.pl[p as usize].library);
        self.pl[p as usize].library = cards;
    }
    pub fn draw(&mut self, p: u8, n: i32) {
        for _ in 0..n {
            match self.pop_top(p) {
                Some(c) => {
                    self.pl[p as usize].hand.push(c);
                    self.stats.cards_drawn[p as usize] += 1;
                }
                None => {
                    say!(self, "{} draws from an empty library", self.name(p));
                    self.pl[p as usize].life = -999;
                    return;
                }
            }
        }
    }
    fn discard_worst(&mut self, p: u8) -> Option<CardId> {
        let i = self.worst_card(p)?;
        let c = self.pl[p as usize].hand.remove(i);
        self.pl[p as usize].gy.push(c);
        say!(self, "    {} discards {}", self.name(p), self.def(c).name);
        Some(c)
    }
    pub fn enter(&mut self, card: CardId, owner: u8, ctrl: u8, x: i32, tapped: bool, haste: bool, attacking: Option<u8>) -> u32 {
        self.enter_as(card, owner, ctrl, x, tapped, haste, attacking, false)
    }
    #[allow(clippy::too_many_arguments)]
    fn enter_as(&mut self, card: CardId, owner: u8, ctrl: u8, x: i32, tapped: bool, haste: bool, attacking: Option<u8>, myriad: bool) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        let mut def = self.def(card);
        let mut m = Perm {
            id, card, owner, ctrl, tapped: tapped || def.r.tapped, sick: true, counters: 0, charge: 0, dmg: 0,
            deathtouched: false, attached: 0, attacking, attacked: false, myriad, hidden: None, orig: None, tp: 0,
            tt: 0, tkw: if haste { HASTE } else { 0 }, tbase: None, tsub: 0, p: 0, t: 0, kw: 0, subs: 0,
        };
        if def.r.copy_eot {
            let best = (0..self.bf.len()).filter(|&i| self.def(self.bf[i].card).types & CREATURE != 0 && !self.def(self.bf[i].card).legendary)
                .max_by(|&a, &b| self.creature_value(a).total_cmp(&self.creature_value(b)));
            if let Some(i) = best {
                m.orig = Some(card);
                m.card = self.bf[i].card;
                m.tkw |= HASTE;
                say!(self, "    {} copies {}", def.name, self.def(m.card).name);
                def = self.def(m.card);
            }
        }
        self.bf.push(m);
        self.refresh();
        let i = self.bf.len() - 1;
        let v = self.view(i);
        if let Some(n) = &def.r.counters {
            let mut c = self.ctx(ctrl, v);
            c.x = x;
            self.bf[i].counters += self.num(n, &c);
        }
        if def.types & CREATURE != 0 {
            for j in 0..i {
                if self.bf[j].ctrl != ctrl { continue }
                if let Some(w) = &self.def(self.bf[j].card).r.enter_with {
                    if self.fits(&w.f, &v, ctrl, self.bf[j].id) { self.bf[i].counters += w.n }
                }
            }
        }
        if def.types & LAND == 0 { self.pl[ctrl as usize].entered += 1 }
        if !def.r.chapters.is_empty() { self.bf[i].charge = x.max(1) }
        self.refresh();
        let v = self.view(i);
        self.emit(Ev::EnterSelf, v, ctrl);
        self.emit(Ev::Enter, v, ctrl);
        if !def.r.chapters.is_empty() { self.chapter(id) }
        id
    }
    /// Runs the Saga's current chapter; sacrifices it after the last.
    fn chapter(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let def = self.def(self.bf[i].card);
        let (n, v, ctrl) = (self.bf[i].charge as usize, self.view(i), self.bf[i].ctrl);
        if let Some(fx) = def.r.chapters.get(n - 1) {
            say!(self, "    {} chapter {n}", def.name);
            let mut c = self.ctx(ctrl, v);
            self.run(fx, &mut c);
        }
        if n >= def.r.chapters.len() {
            if let Some(i) = self.idx(id) { self.leave(i, How::Destroy) }
        }
    }
    /// Takes a permanent off the battlefield; `Destroy` = to the graveyard (dies).
    fn leave(&mut self, i: usize, how: How) {
        let v = self.view(i);
        if how == How::Destroy && v.types & CREATURE != 0 {
            self.emit(Ev::DieSelf, v, v.ctrl);
            self.emit(Ev::Die, v, v.ctrl);
        }
        let m = self.bf.remove(i);
        self.put(&m, how);
    }
    fn put(&mut self, m: &Perm, how: How) {
        let card = m.orig.unwrap_or(m.card);
        let o = m.owner as usize;
        if self.def(card).token || m.myriad { return }
        if self.is_commander(m) {
            self.pl[o].cmd_zone = true;
            return;
        }
        match how {
            How::Destroy => self.pl[o].gy.push(card),
            How::Bounce => self.pl[o].hand.push(card),
            How::Exile => {}
            How::Warp => {
                let k = self.rng.below(self.pl[o].library.len() + 1);
                self.pl[o].library.insert(k, card);
            }
        }
    }

    // ---- triggers
    pub fn emit(&mut self, ev: Ev, it: View, that: u8) {
        let bit = 1u32 << ev as u32;
        let own = matches!(ev, Ev::EnterSelf | Ev::DieSelf | Ev::AttackSelf | Ev::HitSelf);
        for i in 0..self.bf.len() {
            let (card, id, ctrl) = (self.bf[i].card, self.bf[i].id, self.bf[i].ctrl);
            let d = self.def(card);
            if d.trig_mask & bit == 0 || (own && id != it.id) || (ev == Ev::Upkeep && ctrl != that) { continue }
            for (k, t) in d.r.trig.iter().enumerate() {
                if t.on != ev || t.zone != Zone::Battlefield || !(own || self.fits(&t.f, &it, ctrl, id)) { continue }
                let src = self.view(i);
                // "attacks for the first time" is only true now
                if let Some(c) = &t.cond {
                    let mut x = self.ctx(ctrl, src);
                    (x.it, x.that) = (it, that);
                    if !self.cond(c, &x) { continue }
                }
                self.queue.push(Pending { src, ctrl, idx: k as u8, it, that });
            }
        }
        for q in 0..self.pl.len() {
            if !self.pl[q].gy_cards || !self.pl[q].alive { continue }
            for j in 0..self.pl[q].gy.len() {
                let c = self.pl[q].gy[j];
                for (k, t) in self.def(c).r.trig.iter().enumerate() {
                    if t.zone == Zone::Graveyard && t.on == ev && self.fits(&t.f, &it, q as u8, 0) {
                        self.queue.push(Pending { src: self.card_view(c, q as u8), ctrl: q as u8, idx: k as u8, it, that });
                    }
                }
            }
        }
    }
    /// State-based actions and triggers until nothing is left to do.
    pub fn settle(&mut self) {
        let mut n = 0;
        loop {
            self.refresh();
            self.state_based();
            if self.over { self.queue.clear(); return }
            if self.queue.is_empty() { return }
            n += 1;
            if n > 2000 {
                say!(self, "!! trigger limit reached");
                self.queue.clear();
                return;
            }
            let q = self.queue.remove(0);
            if !self.pl[q.ctrl as usize].alive { continue }
            let t = &self.def(q.src.card).r.trig[q.idx as usize];
            let mut c = Ctx { ctrl: q.ctrl, src: q.src, it: q.it, that: q.that, x: 0, used: vec![] };
            if let Some(k) = &t.cond {
                if !matches!(k, Cond::FirstAttack | Cond::MostLife) && !self.cond(k, &c) { continue }
            }
            if let Some(cost) = &t.pay {
                if !self.can_pay(q.ctrl, cost, None, 0) { continue }
                self.pay(q.ctrl, cost, None, 0);
            }
            say!(self, "    {} triggers", self.def(q.src.card).name);
            self.run(&t.fx, &mut c);
        }
    }
    #[cfg(test)]
    pub fn drop_triggers(&mut self) {
        self.queue.clear();
    }
    fn state_based(&mut self) {
        // legend rule: keep the newest
        for i in (0..self.bf.len()).rev() {
            let m = &self.bf[i];
            if self.def(m.card).legendary && !m.myriad
                && self.bf[i + 1..].iter().any(|o| o.card == m.card && o.ctrl == m.ctrl && !o.myriad) {
                self.leave(i, How::Destroy);
            }
        }
        let dying: Vec<u32> = self.bf.iter().filter(|m| self.def(m.card).types & CREATURE != 0
            && (m.t <= 0 || (m.kw & INDESTRUCTIBLE == 0 && (m.deathtouched || m.dmg >= m.t)))).map(|m| m.id).collect();
        if !dying.is_empty() {
            for &id in &dying {
                let i = self.idx(id).unwrap();
                let v = self.view(i);
                say!(self, "    {} ({}) dies", self.def(v.card).name, self.name(v.ctrl));
                self.emit(Ev::DieSelf, v, v.ctrl);
                self.emit(Ev::Die, v, v.ctrl);
            }
            for id in dying {
                let i = self.idx(id).unwrap();
                let m = self.bf.remove(i);
                self.put(&m, How::Destroy);
            }
            self.refresh();
        }
        for p in 0..self.pl.len() {
            if self.pl[p].alive && (self.pl[p].life <= 0 || self.pl[p].cmd_dmg.iter().any(|&d| d >= 21)) {
                say!(self, "*** {} is out", self.name(p as u8));
                self.pl[p].alive = false;
                self.pl[p].out_turn = self.turn;
                self.bf.retain(|m| m.owner != p as u8 && m.ctrl != p as u8);
                if self.monarch == Some(p as u8) {
                    self.monarch = if self.active != p as u8 { Some(self.active) } else { self.opps(p as u8).first().copied() };
                }
            }
        }
        if self.pl.iter().filter(|p| p.alive).count() <= 1 { self.over = true }
    }
    pub fn dmg_player(&mut self, q: u8, n: i32, src: &View, combat: bool) {
        if n <= 0 || !self.pl[q as usize].alive { return }
        self.pl[q as usize].life -= n;
        self.pl[q as usize].dmg_turn += n;
        self.stats.dmg_dealt[src.ctrl as usize] += n;
        if combat && src.commander { self.pl[q as usize].cmd_dmg[src.ctrl as usize] += n }
        if src.kw & LIFELINK != 0 { self.pl[src.ctrl as usize].life += n }
        if combat && self.monarch == Some(q) { self.set_monarch(src.ctrl) }
    }
    pub fn dmg_perm(&mut self, i: usize, n: i32, src: &View) {
        if n <= 0 { return }
        self.bf[i].dmg += n;
        self.bf[i].deathtouched |= src.kw & DEATHTOUCH != 0;
        if src.kw & LIFELINK != 0 { self.pl[src.ctrl as usize].life += n }
    }
    pub fn set_monarch(&mut self, p: u8) {
        if self.monarch != Some(p) { say!(self, "    {} becomes the monarch", self.name(p)) }
        self.monarch = Some(p);
    }

    // ---- effects
    fn each(&self, f: &Filter, c: &Ctx) -> Vec<u32> {
        (0..self.bf.len()).filter(|&i| self.fits(f, &self.view(i), c.ctrl, c.src.id)).map(|i| self.bf[i].id).collect()
    }
    fn players(&self, s: &Sel, c: &Ctx) -> Vec<u8> {
        match s {
            Sel::Opps => self.opps(c.ctrl),
            Sel::Players => (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect(),
            Sel::ThatPlayer => vec![c.that],
            _ => vec![c.ctrl],
        }
    }
    fn target_event(&mut self, i: usize, by: u8) {
        if self.bf[i].ctrl != by {
            let v = self.view(i);
            self.emit(Ev::Targeted, v, by);
        }
    }
    pub fn run(&mut self, fxs: &'static [Fx], c: &mut Ctx) {
        for fx in fxs {
            if self.over { return }
            self.apply(fx, c);
            self.refresh();
        }
    }
    fn apply(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Damage { n, to } => {
                let n = self.num(n, c);
                match to {
                    Sel::Opps | Sel::Players | Sel::You | Sel::ThatPlayer => {
                        for q in self.players(to, c) { self.dmg_player(q, n, &c.src, false) }
                    }
                    Sel::Each(f) => for id in self.each(f, c) {
                        let i = self.idx(id).unwrap();
                        self.dmg_perm(i, n, &c.src);
                    },
                    _ => match self.pick_damage_target(to, n, c) {
                        Some(crate::pilot::Target::Player(q)) => {
                            say!(self, "    {n} damage to {}", self.name(q));
                            self.dmg_player(q, n, &c.src, false)
                        }
                        Some(crate::pilot::Target::Perm(i)) => {
                            say!(self, "    {n} damage to {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                            c.used.push(self.bf[i].id);
                            self.dmg_perm(i, n, &c.src);
                            self.target_event(i, me);
                        }
                        None => {}
                    },
                }
            }
            Fx::Remove { how, to } => {
                let ids: Vec<u32> = match to {
                    Sel::Src => vec![c.src.id],
                    Sel::It => vec![c.it.id],
                    Sel::Each(f) => self.each(f, c),
                    _ => self.pick_removal_target(to, *how, c).map(|i| self.bf[i].id).into_iter().collect(),
                };
                for id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    if matches!(to, Sel::Target(_)) { self.target_event(i, me) }
                    if *how == How::Destroy && self.bf[i].kw & INDESTRUCTIBLE != 0 { continue }
                    let (card, owner) = (self.bf[i].orig.unwrap_or(self.bf[i].card), self.bf[i].owner);
                    say!(self, "    {:?} {} ({})", how, self.def(card).name, self.name(owner));
                    self.leave(i, *how);
                    if *how == How::Warp {
                        if let Some(top) = self.pop_top(owner) {
                            if self.def(top).types & PERMANENT != 0 {
                                say!(self, "    {} gets {}", self.name(owner), self.def(top).name);
                                self.enter(top, owner, owner, 0, false, false, None);
                            } else {
                                self.pl[owner as usize].library.push(top);
                            }
                        }
                    }
                }
            }
            Fx::Draw { n, who } => {
                let n = self.num(n, c);
                for q in self.players(who, c) { self.draw(q, n) }
            }
            Fx::Rummage { discard, draw } => {
                let mut k = 0;
                while k < *discard && self.wants_rummage(me, *draw) && self.discard_worst(me).is_some() { k += 1 }
                if k > 0 { self.draw(me, *draw) }
            }
            Fx::Wheel => {
                let mut k = 0;
                while self.wants_rummage(me, 1) && self.discard_worst(me).is_some() { k += 1 }
                self.draw(me, k);
            }
            Fx::Token { name, n, tapped } => {
                let n = self.num(n, c);
                let card = self.db.index[name];
                if n > 0 { say!(self, "    {} makes {n} {name}", self.name(me)) }
                for _ in 0..n.min(200) { self.enter(card, me, me, 0, *tapped, false, None); }
            }
            Fx::Counters { n, to } => {
                let n = self.num(n, c);
                for id in self.sel_perms(to, c) {
                    if let Some(i) = self.idx(id) { self.bf[i].counters += n }
                }
            }
            Fx::Charge { n } => {
                let n = self.num(n, c);
                if let Some(i) = self.idx(c.src.id) { self.bf[i].charge += n }
            }
            Fx::Pump { p, t, kw, to } => {
                let (p, t) = (self.num(p, c), self.num(t, c));
                for id in self.sel_perms(to, c) {
                    if let Some(i) = self.idx(id) {
                        self.bf[i].tp += p;
                        self.bf[i].tt += t;
                        self.bf[i].tkw |= kw.0;
                    }
                }
            }
            Fx::Become { pt, sub, kw } => if let Some(i) = self.idx(c.src.id) {
                self.bf[i].tbase = pt.or(self.bf[i].tbase);
                self.bf[i].tsub |= sub_bit(sub);
                self.bf[i].tkw |= kw.0;
            },
            Fx::Life { n, who } => {
                let n = self.num(n, c);
                for q in self.players(who, c) { self.pl[q as usize].life += n }
            }
            Fx::Impulse { n, until, burn } => {
                let n = self.num(n, c);
                // "until your next turn's end" = this player's next turn in the rotation
                let until = self.turn + if *until == Until::Eot { 0 } else { self.pl.iter().filter(|p| p.alive).count() as u32 };
                for _ in 0..n {
                    let Some(card) = self.pop_top(me) else { break };
                    say!(self, "    exiles {} (playable)", self.def(card).name);
                    self.pl[me as usize].exile.push(Playable { card, until, burn: *burn });
                }
            }
            Fx::ExtraCombat => {
                say!(self, "    an additional combat phase");
                for m in &mut self.bf { if m.attacking.is_some() { m.tapped = false } }
                self.extra_combat += 1;
            }
            Fx::Dig { n, f } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let best = (0..seen.len()).filter(|&k| self.fits(f, &self.card_view(seen[k], me), me, 0))
                    .max_by_key(|&k| self.def(seen[k]).mv);
                if let Some(k) = best {
                    let card = seen.remove(k);
                    say!(self, "    finds {}", self.def(card).name);
                    self.pl[me as usize].hand.push(card);
                }
                self.to_bottom(me, seen);
            }
            Fx::Regrow { f } => {
                let gy = &self.pl[me as usize].gy;
                let best = (0..gy.len()).filter(|&k| self.fits(f, &self.card_view(gy[k], me), me, 0)).max_by_key(|&k| self.def(gy[k]).mv);
                if let Some(k) = best {
                    let card = self.pl[me as usize].gy.remove(k);
                    say!(self, "    returns {} to hand", self.def(card).name);
                    self.pl[me as usize].hand.push(card);
                }
            }
            Fx::RegrowSelf => if let Some(k) = self.pl[me as usize].gy.iter().position(|&x| x == c.src.card) {
                self.pl[me as usize].gy.remove(k);
                self.pl[me as usize].hand.push(c.src.card);
            },
            Fx::Monarch => self.set_monarch(me),
            Fx::FreeCast { max, discover } => {
                let mut rest = vec![];
                while let Some(card) = self.pop_top(me) {
                    let d = self.def(card);
                    if d.types & LAND != 0 || (*discover && d.mv > *max) {
                        rest.push(card);
                        continue;
                    }
                    if d.mv <= *max && self.wants_free(me, card) {
                        self.resolve_spell(me, card, 0, false);
                    } else {
                        say!(self, "    {} to hand", d.name);
                        self.pl[me as usize].hand.push(card);
                    }
                    if *discover {
                        for _ in 0..(*max - d.mv).max(0) { self.enter(self.db.treasure, me, me, 0, true, false, None); }
                    }
                    break;
                }
                // Breaching Dragonstorm leaves the skipped cards in exile, discover puts them on the bottom
                if *discover { self.to_bottom(me, rest) }
            }
            Fx::AddMana { n, c: col } => {
                let n = self.num(n, c);
                let k = COLORS.iter().position(|x| x == col).unwrap_or(5);
                say!(self, "    adds {n} {col}");
                self.pl[me as usize].pool[k] += n;
            }
            Fx::CheatAttacking { f } => {
                let h = &self.pl[me as usize].hand;
                let best = (0..h.len()).filter(|&k| self.fits(f, &self.card_view(h[k], me), me, 0) && self.def(h[k]).cost.x == 0)
                    .max_by_key(|&k| self.def(h[k]).mv);
                if let Some(k) = best {
                    let card = self.pl[me as usize].hand.remove(k);
                    say!(self, "    puts {} onto the battlefield attacking", self.def(card).name);
                    self.enter(card, me, me, 0, true, false, Some(c.that));
                }
            }
            Fx::Hideaway { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                if let Some(k) = (0..seen.len()).max_by_key(|&k| self.def(seen[k]).mv) {
                    let card = seen.remove(k);
                    if let Some(i) = self.idx(c.src.id) { self.bf[i].hidden = Some(card) }
                }
                self.to_bottom(me, seen);
            }
            Fx::PlayHidden => if let Some(card) = self.idx(c.src.id).and_then(|i| self.bf[i].hidden.take()) {
                if self.def(card).types & LAND != 0 { self.enter(card, me, me, 0, false, false, None); }
                else { self.resolve_spell(me, card, 0, false) }
            },
            Fx::Ignite => {
                let best = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.def(self.bf[i].card).types & CREATURE != 0).max_by_key(|&i| self.bf[i].p);
                if let Some(i) = best {
                    let v = self.view(i);
                    for j in 0..self.bf.len() {
                        if j != i && self.def(self.bf[j].card).types & CREATURE != 0 { self.dmg_perm(j, v.p, &v) }
                    }
                    for q in self.opps(me) { self.dmg_player(q, v.p, &v, false) }
                }
            }
            Fx::PayRedDamage => {
                let mut n = 0;
                while self.can_pay(me, &Cost { c: [0, 0, 0, n + 1, 0], g: 0, x: 0 }, None, 0) && n < 60 { n += 1 }
                if n > 0 && self.pick_damage_target(&Sel::AnyTarget, n as i32, c).is_some() {
                    self.pay(me, &Cost { c: [0, 0, 0, n, 0], g: 0, x: 0 }, None, 0);
                    match self.pick_damage_target(&Sel::AnyTarget, n as i32, c).unwrap() {
                        crate::pilot::Target::Player(q) => self.dmg_player(q, n as i32, &c.src, false),
                        crate::pilot::Target::Perm(i) => self.dmg_perm(i, n as i32, &c.src),
                    }
                }
            }
            Fx::Choose { of } => {
                let k = self.pick_mode(of, c);
                self.run(&of[k], c);
            }
            Fx::Counter { .. } => {} // only in the counter window (cast)
        }
    }
    fn sel_perms(&self, s: &Sel, c: &Ctx) -> Vec<u32> {
        match s {
            Sel::Src => vec![c.src.id],
            Sel::It => vec![c.it.id],
            Sel::Each(f) => self.each(f, c),
            Sel::Target(f) => (0..self.bf.len()).filter(|&i| self.fits(f, &self.view(i), c.ctrl, c.src.id))
                .max_by(|&a, &b| self.creature_value(a).total_cmp(&self.creature_value(b))).map(|i| self.bf[i].id).into_iter().collect(),
            _ => vec![],
        }
    }

    // ---- playing cards
    fn take(&mut self, p: u8, f: From) -> CardId {
        let q = &mut self.pl[p as usize];
        match f {
            From::Hand(i) => q.hand.remove(i),
            From::Exile(i) => q.exile.remove(i).card,
            From::Top => q.library.pop().unwrap(),
            From::Cmd => {
                q.cmd_zone = false;
                q.tax += 2;
                let t = self.turn;
                if self.stats.cmd_cast[p as usize] == 0 { self.stats.cmd_cast[p as usize] = t }
                self.deck(p).commander
            }
        }
    }
    pub fn legal(&self, p: u8, a: Action) -> bool {
        match a {
            Action::Pass => true,
            Action::Land(f) => self.pl[p as usize].land_drops > 0 && self.from_card(p, f).map_or(false, |c| self.def(c).types & LAND != 0),
            Action::Cast(f, x) => {
                let Some(card) = self.from_card(p, f) else { return false };
                let d = self.def(card);
                let x = if d.cost.x > 0 { x } else { 0 };
                let hand = self.pl[p as usize].hand.len() as i32 - matches!(f, From::Hand(_)) as i32;
                d.types & LAND == 0 && hand >= d.r.discard_cost
                    && self.can_pay(p, &self.spell_cost(p, card, f, x), Some(&self.card_view(card, p)), 0)
            }
            Action::Ability(id, k) => {
                let Some(i) = self.idx(id) else { return false };
                let m = &self.bf[i];
                let Some(a) = self.def(m.card).r.act.get(k as usize) else { return false };
                let ready = !m.tapped && !(self.def(m.card).types & CREATURE != 0 && m.sick && m.kw & HASTE == 0);
                m.ctrl == p && (!a.tap || ready) && m.charge >= a.charge && self.pl[p as usize].life > a.life
                    && a.cond.as_ref().map_or(true, |k| self.cond(k, &self.ctx(p, self.view(i))))
                    && self.can_pay(p, &a.cost, None, if a.tap || a.sac { id } else { 0 })
            }
            Action::Equip(e, t) => {
                let (Some(i), Some(j)) = (self.idx(e), self.idx(t)) else { return false };
                self.bf[i].ctrl == p && self.bf[j].ctrl == p && self.bf[i].attached != t
                    && self.def(self.bf[i].card).r.equip.as_ref().map_or(false, |q| self.can_pay(p, &q.cost, None, 0))
            }
            Action::Cycle(h) => self.pl[p as usize].hand.get(h).map_or(false, |&c| {
                self.def(c).r.cycle.as_ref().map_or(false, |k| self.can_pay(p, k, None, 0))
            }),
        }
    }
    pub fn act(&mut self, p: u8, a: Action) {
        match a {
            Action::Pass => {}
            Action::Land(f) => {
                self.pl[p as usize].land_drops -= 1;
                let card = self.take(p, f);
                say!(self, "  land: {}", self.def(card).name);
                self.enter(card, p, p, 0, false, false, None);
            }
            Action::Cast(f, x) => {
                let card = self.from_card(p, f).unwrap();
                let d = self.def(card);
                let v = self.card_view(card, p);
                let cost = self.spell_cost(p, card, f, if d.cost.x > 0 { x } else { 0 });
                let mut haste = self.pay(p, &cost, Some(&v), 0);
                haste |= f == From::Top;
                self.take(p, f);
                say!(self, "  cast {}{} for {}{}", d.name, if d.cost.x > 0 { format!(" (X={x})") } else { String::new() }, cost.mv(),
                     match f { From::Hand(_) => "", From::Cmd => " from the command zone", From::Exile(_) => " from exile", From::Top => " from the top of the library" });
                for _ in 0..d.r.discard_cost { self.discard_worst(p); }
                if self.countered(p, card) {
                    if f == From::Cmd { self.pl[p as usize].cmd_zone = true } else { self.pl[p as usize].gy.push(card) }
                    self.emit(Ev::Cast, v, p);
                } else {
                    self.emit(Ev::Cast, v, p);
                    self.settle();
                    if self.over || !self.pl[p as usize].alive { return }
                    self.resolve_spell_inner(p, card, x, haste);
                }
            }
            Action::Ability(id, k) => {
                let i = self.idx(id).unwrap();
                let v = self.view(i);
                let ab = &self.def(v.card).r.act[k as usize];
                self.pay(p, &ab.cost, None, if ab.tap || ab.sac { id } else { 0 });
                say!(self, "  activate {}", self.def(v.card).name);
                let i = self.idx(id).unwrap();
                self.bf[i].tapped |= ab.tap;
                self.bf[i].charge -= ab.charge;
                self.pl[p as usize].life -= ab.life;
                if ab.sac { self.leave(i, How::Destroy) }
                let mut c = self.ctx(p, v);
                self.run(&ab.fx, &mut c);
            }
            Action::Equip(e, t) => {
                let i = self.idx(e).unwrap();
                let q = self.def(self.bf[i].card).r.equip.as_ref().unwrap();
                self.pay(p, &q.cost, None, 0);
                let (i, j) = (self.idx(e).unwrap(), self.idx(t).unwrap());
                say!(self, "  equip {} to {}", self.def(self.bf[i].card).name, self.def(self.bf[j].card).name);
                self.bf[i].attached = t;
            }
            Action::Cycle(h) => {
                let card = self.pl[p as usize].hand.remove(h);
                self.pay(p, self.def(card).r.cycle.as_ref().unwrap(), None, 0);
                say!(self, "  cycle {}", self.def(card).name);
                self.pl[p as usize].gy.push(card);
                self.draw(p, 1);
            }
        }
        self.settle();
    }
    /// A free spell (discover, hideaway): still a cast, so cast triggers happen.
    fn resolve_spell(&mut self, p: u8, card: CardId, x: i32, haste: bool) {
        say!(self, "    casts {} free", self.def(card).name);
        let v = self.card_view(card, p);
        self.emit(Ev::Cast, v, p);
        self.resolve_spell_inner(p, card, x, haste);
    }
    fn resolve_spell_inner(&mut self, p: u8, card: CardId, x: i32, haste: bool) {
        let d = self.def(card);
        if d.types & PERMANENT != 0 {
            self.enter(card, p, p, x, false, haste, None);
        } else {
            let mut c = self.ctx(p, self.card_view(card, p));
            c.x = x;
            self.run(&d.r.spell, &mut c);
            self.pl[p as usize].gy.push(card);
        }
    }
    /// Each opponent in turn may counter the spell.
    fn countered(&mut self, p: u8, card: CardId) -> bool {
        if self.def(card).kw & UNCOUNTERABLE != 0 { return false }
        let v = self.card_view(card, p);
        for q in self.opps(p) {
            for h in 0..self.pl[q as usize].hand.len() {
                let k = self.pl[q as usize].hand[h];
                let hit = self.def(k).r.spell.iter().any(|fx| matches!(fx, Fx::Counter { f } if self.fits(f, &v, q, 0)));
                if hit && self.legal(q, Action::Cast(From::Hand(h), 0)) && self.wants_counter(q, card) {
                    say!(self, "  {} responds:", self.name(q));
                    self.act(q, Action::Cast(From::Hand(h), 0));
                    // our counter may have been countered in turn: then it did nothing. One level is enough here.
                    return true;
                }
            }
        }
        false
    }

    // ---- turns
    pub fn begin_turn(&mut self) {
        self.turn += 1;
        self.phase = Phase::Main1;
        let p = self.active;
        for q in &mut self.pl {
            q.dmg_turn = 0;
            q.entered = 0;
        }
        self.pl[p as usize].land_drops = 1;
        for m in &mut self.bf {
            if m.ctrl == p {
                m.tapped = false;
                m.sick = false;
            }
            m.attacked = false;
        }
        let v = self.card_view(self.deck(p).commander, p);
        if self.log.is_some() {
            let lives: Vec<String> = self.pl.iter().map(|q| if q.alive { q.life.to_string() } else { "-".into() }).collect();
            let s = format!("== turn {} (round {}) {} | life {}", self.turn, (self.turn - 1) / self.pl.len() as u32 + 1, self.name(p), lives.join("/"));
            self.log.as_mut().unwrap().push(s);
        }
        self.emit(Ev::Upkeep, v, p);
        self.settle();
        if self.over || !self.pl[p as usize].alive { return }
        self.draw(p, 1);
        if self.log.is_some() {
            let hand: Vec<&str> = self.pl[p as usize].hand.iter().map(|&c| self.def(c).name.as_str()).collect();
            let s = format!("  hand: {}", hand.join(", "));
            self.log.as_mut().unwrap().push(s);
        }
        self.settle();
        // Sagas after the draw step
        let sagas: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && !self.def(m.card).r.chapters.is_empty()).map(|m| m.id).collect();
        for id in sagas {
            if let Some(i) = self.idx(id) {
                self.bf[i].charge += 1;
                self.chapter(id);
                self.settle();
            }
        }
    }
    pub fn end_turn(&mut self) {
        let p = self.active;
        if self.pl[p as usize].alive && !self.over {
            let burn: i32 = self.pl[p as usize].exile.iter().map(|e| e.burn).sum();
            if burn > 0 {
                let v = self.card_view(self.deck(p).commander, p);
                let v = View { commander: false, ..v };
                say!(self, "  {burn} damage to each opponent for unplayed exiled cards");
                for q in self.opps(p) { self.dmg_player(q, burn, &v, false) }
                for e in &mut self.pl[p as usize].exile { e.burn = 0 }
            }
            if self.monarch == Some(p) { self.draw(p, 1) }
            self.settle();
            while self.pl[p as usize].hand.len() > 7 { self.discard_worst(p); }
        }
        // Leyline Tyrant: red mana stays, so everything left is tapped for it
        for i in 0..self.pl.len() {
            let keep = self.bf.iter().any(|m| m.ctrl == i as u8 && self.def(m.card).r.keep_red);
            let red = if keep { self.pl[i].pool[3] } else { 0 };
            self.pl[i].pool = [0, 0, 0, red, 0, 0];
            if keep && i as u8 == p {
                let s: Vec<(usize, i32)> = self.sources(p, None, 0).iter().filter(|s| s.mask & 8 != 0 && !s.sac).map(|s| (s.i, s.n)).collect();
                for (k, n) in s {
                    self.bf[k].tapped = true;
                    self.pl[i].pool[3] += n;
                }
            }
            let turn = self.turn;
            self.pl[i].exile.retain(|e| e.until > turn);
        }
        for m in &mut self.bf {
            m.dmg = 0;
            m.deathtouched = false;
            (m.tp, m.tt, m.tkw, m.tbase, m.tsub) = (0, 0, 0, None, 0);
            if let Some(o) = m.orig.take() { m.card = o }
        }
        self.settle();
        self.end_step_instants();
        let n = self.pl.len() as u8;
        if !self.over {
            loop {
                self.active = (self.active + 1) % n;
                if self.pl[self.active as usize].alive { break }
            }
        }
    }
    /// From wherever this turn is to its end.
    pub fn finish_turn(&mut self) {
        let p = self.active;
        let ok = |g: &Game| !g.over && g.pl[p as usize].alive;
        if self.phase == Phase::Main1 && ok(self) {
            self.main_phase();
            self.phase = Phase::Combat;
        }
        if self.phase == Phase::Combat && ok(self) {
            self.combats(None);
            self.phase = Phase::Main2;
        }
        if ok(self) && !self.passed { self.main_phase() }
        self.passed = false;
        self.end_turn();
    }
    pub fn play(&mut self) {
        while !self.over && self.turn < self.set.max_turns {
            self.begin_turn();
            self.finish_turn();
        }
    }

    // ---- combat
    /// One combat after another while effects add them; `first`: attacks already chosen (Monte Carlo).
    pub fn combats(&mut self, first: Option<Vec<(u32, u8)>>) {
        let mut next = first;
        let mut n = 0;
        loop {
            let att = match next.take() { Some(a) => a, None => self.choose_attacks() };
            if !att.is_empty() { self.combat(&att) }
            if self.extra_combat == 0 || self.over || !self.pl[self.active as usize].alive || n > 20 { break }
            self.extra_combat -= 1;
            n += 1;
        }
        self.extra_combat = 0;
    }
    pub fn can_attack(&self, m: &Perm) -> bool {
        self.def(m.card).types & CREATURE != 0 && m.ctrl == self.active && !m.tapped && (!m.sick || m.kw & HASTE != 0)
            && m.kw & CANT_ATTACK == 0
    }
    pub fn combat(&mut self, att: &[(u32, u8)]) {
        let p = self.active;
        for &(id, q) in att {
            let Some(i) = self.idx(id) else { continue };
            self.bf[i].attacking = Some(q);
            if self.bf[i].kw & VIGILANCE == 0 { self.bf[i].tapped = true }
            say!(self, "  attack {} with {} {}/{}", self.name(q), self.def(self.bf[i].card).name, self.bf[i].p, self.bf[i].t);
        }
        for &(id, q) in att {
            let Some(i) = self.idx(id) else { continue };
            let v = self.view(i);
            if v.kw & DETHRONE != 0 && self.most_life(q) { self.bf[i].counters += 1 }
            self.emit(Ev::AttackSelf, v, q);
            self.emit(Ev::Attack, v, q);
            self.bf[i].attacked = true;
            if v.kw & MYRIAD != 0 {
                for o in self.opps(p) {
                    if o == q { continue }
                    self.enter_as(v.card, p, p, 0, true, false, Some(o), true);
                }
            }
        }
        self.settle();
        if !self.over && self.pl[p as usize].alive {
            let mut blocks: Vec<(u32, u8, Vec<u32>)> =
                self.bf.iter().filter_map(|m| m.attacking.filter(|&q| self.pl[q as usize].alive).map(|q| (m.id, q, vec![]))).collect();
            for q in self.opps(p) { self.choose_blocks(q, &mut blocks) }
            for (a, _, b) in &blocks {
                for &k in b {
                    say!(self, "  {} blocks {}", self.def(self.bf[self.idx(k).unwrap()].card).name, self.def(self.bf[self.idx(*a).unwrap()].card).name);
                }
            }
            self.combat_tricks(&blocks);
            self.combat_damage(&blocks);
        }
        self.bf.retain(|m| !m.myriad);
        for m in &mut self.bf { m.attacking = None }
        self.settle();
    }
    pub fn combat_damage(&mut self, blocks: &[(u32, u8, Vec<u32>)]) {
        let was_first = |k: u32| k & (FIRST | DOUBLE) != 0;
        let any_first = blocks.iter().any(|(a, _, b)| b.iter().chain([a]).any(|&id| self.idx(id).map_or(false, |i| was_first(self.bf[i].kw))));
        let mut struck: Vec<u32> = vec![];
        for step in if any_first { 0..2 } else { 1..2 } {
            let deals = |m: &Perm, struck: &[u32]| if step == 0 { was_first(m.kw) } else { !struck.contains(&m.id) || m.kw & DOUBLE != 0 };
            let mut now = vec![];
            let mut hits: Vec<(View, u8)> = vec![];
            // everything is read before any damage is dealt
            let mut to_perm: Vec<(u32, i32, View)> = vec![];
            let mut to_player: Vec<(u8, i32, View)> = vec![];
            for (a, q, b) in blocks {
                let Some(i) = self.idx(*a) else {
                    continue;
                };
                let v = self.view(i);
                let alive: Vec<usize> = b.iter().filter_map(|&k| self.idx(k)).collect();
                if deals(&self.bf[i], &struck) {
                    now.push(v.id);
                    let mut left = v.p.max(0);
                    for (k, &j) in alive.iter().enumerate() {
                        let need = if v.kw & DEATHTOUCH != 0 { 1 } else { (self.bf[j].t - self.bf[j].dmg).max(0) };
                        let last = k + 1 == alive.len() && v.kw & TRAMPLE == 0;
                        let n = if last { left } else { left.min(need) };
                        to_perm.push((self.bf[j].id, n, v));
                        left -= n;
                    }
                    if b.is_empty() || v.kw & TRAMPLE != 0 {
                        if left > 0 {
                            to_player.push((*q, left, v));
                            hits.push((v, *q));
                        }
                    }
                }
                for &j in &alive {
                    if deals(&self.bf[j], &struck) {
                        now.push(self.bf[j].id);
                        to_perm.push((v.id, self.bf[j].p, self.view(j)));
                    }
                }
            }
            struck.extend(now);
            for (id, n, v) in to_perm { if let Some(i) = self.idx(id) { self.dmg_perm(i, n, &v) } }
            for (q, n, v) in &to_player {
                self.dmg_player(*q, *n, v, true);
                say!(self, "    {} deals {n} to {} (life {})", self.def(v.card).name, self.name(*q), self.pl[*q as usize].life);
            }
            for (v, q) in &hits { self.emit(Ev::HitSelf, *v, *q) }
            for q in 0..self.pl.len() as u8 { self.emit_batch(&hits, q) }
            self.settle();
            if self.over { return }
        }
    }
    /// "Whenever one or more ... deal combat damage to a player": once per damaged player.
    fn emit_batch(&mut self, hits: &[(View, u8)], q: u8) {
        for i in 0..self.bf.len() {
            let (id, ctrl) = (self.bf[i].id, self.bf[i].ctrl);
            let d = self.def(self.bf[i].card);
            if d.trig_mask & 1 << Ev::HitAny as u32 == 0 { continue }
            for (k, t) in d.r.trig.iter().enumerate() {
                if t.on != Ev::HitAny { continue }
                if let Some((v, _)) = hits.iter().find(|(v, o)| *o == q && self.fits(&t.f, v, ctrl, id)) {
                    self.queue.push(Pending { src: self.view(i), ctrl, idx: k as u8, it: *v, that: q });
                }
            }
        }
    }
}
