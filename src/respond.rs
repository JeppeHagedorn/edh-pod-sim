//! A person's answers at instant speed: counterspells, saving what is about to go, stopping a combo, fights and the end of a
//! turn. Each window offers what the rules allow and the person can pay for, says what is happening, and has the pilot's answer
//! as its hint. What aims at the person (`human_answer` with `direct`) is asked even while they pass.
use super::*;
use crate::human::When;
use crate::say;

/// Keywords that matter only while blockers are chosen.
const EVASION: u64 = UNBLOCKABLE | ONLY_WALLS | FLYING | REACH | MENACE | EVADE_SMALL | EVADE_BIG | SKULK | ONE_BLOCKER | THREE_BLOCKERS | ISLANDWALK | SWAMPWALK | PLAINSWALK | MOUNTAINWALK | FORESTWALK | PASSES | NONBASICWALK | FEAR | SCARES | SHADOW | HASTE | VIGILANCE;

/// A spell that is the same with x = 1 as with 0: no other cost, kicker or modes.
fn plain(g: &Game, q: u8, f: From) -> bool {
    g.from_card(q, f).map(|c| g.def(c)).is_some_and(|d| d.types & (INSTANT | SORCERY) != 0 && d.r.other.is_none() && d.r.kicker.is_none() && d.r.spree.is_empty())
}

/// Trials of a play before one's own spell resolves (`best_first`).
const DRAWS: u64 = 12;

type Blocks<'a> = Option<&'a [(u32, u8, Vec<u32>)]>;

impl Game {
    /// Is there a person at this table? (not in copies)
    pub(super) fn seated(&self) -> bool { self.human.as_ref().is_some_and(|h| h.seat < 200) }
    fn person(&self) -> Option<u8> { self.human.as_ref().map(|h| h.seat).filter(|&q| (q as usize) < self.pl.len() && self.depth == 0 && self.pl[q as usize].alive) }
    /// Player q's, seen by the person: "your ", "P2 giada's ".
    fn whose(&self, q: u8) -> String { if self.is_human(q) { "your ".into() } else { format!("{}'s ", self.name(q)) } }
    fn named(&self, id: u32) -> &'static str { self.idx(id).map_or("?", |i| self.def(self.bf[i].card).name.as_str()) }
    /// "A, B, C and 2 more"
    fn listed(&self, ids: &[u32]) -> String {
        let mut n: Vec<&str> = vec![];
        for &x in ids { let x = self.named(x); if !n.contains(&x) { n.push(x) } }
        let more = n.len().saturating_sub(4);
        n.truncate(4);
        if more > 0 { return format!("{} and {more} more", n.join(", ")) }
        match n.split_last() { Some((l, r)) if !r.is_empty() => format!("{} and {l}", r.join(", ")), Some((l, _)) => l.to_string(), None => String::new() }
    }

    // ---- spells on the stack
    /// With a person at the table a spell's one target is chosen as it is cast, so that the question can name it and it stays.
    pub(super) fn declare(&mut self) {
        // --- moves (targets of a spell, named before it resolves)
        if !self.seated() && !(self.any.ivy && self.mirrored()) || self.depth > 0 { return }
        let Some(s) = self.stack.last().copied() else { return };
        if s.target.is_some() || self.is_human(s.ctrl) { return }
        let d = self.def(s.card);
        let t = match d.r.equip.as_ref().filter(|q| q.aura.is_some() && !q.grave) {
            Some(q) => self.pick_aura_target(s.ctrl, q, 0).map(|i| self.bf[i].id),
            None if d.types & (INSTANT | SORCERY) != 0 => match self.other_targets(s.ctrl) { None if self.any.ivy => self.trick_aim(&s), t => t.map(|t| t.0) },
            None => None,
        };
        if let Some(s) = self.stack.last_mut() { s.target = t }
    }
    /// "P2 giada casts Murder on your Ornithopter", and whether it is aimed at the person.
    pub(super) fn told(&self, q: u8, p: u8, card: CardId, x: i32) -> (String, bool) {
        let d = self.def(card);
        let mut s = format!("{} {}", if p == q { "You".into() } else { self.name(p) }, if p == q { "cast " } else { "casts " }) + &d.name;
        if d.cost.x > 0 { s += &format!(" (X = {x})") }
        let n = self.stack.len();
        let Some(top) = self.stack.last().filter(|s| s.card == card && s.ctrl == p) else { return (s, false) };
        if let (Some(o), true) = (n.checked_sub(2).map(|k| self.stack[k]), d.r.spell.iter().any(|f| matches!(f, Fx::Counter { .. }))) {
            return (format!("{s} on {}{}", self.whose(o.ctrl), self.def(o.card).name), o.ctrl == q);
        }
        let Some(t) = top.target else { return (s, false) };
        if t & PLAYER != 0 {
            let o = (t & !PLAYER) as u8;
            return (format!("{s} on {}", if o == q { "you".into() } else { self.name(o) }), o == q);
        }
        let Some(i) = self.idx(t) else { return (s, false) };
        let o = self.bf[i].ctrl;
        (format!("{s} on {}{}", if o == p && p != q { "their own ".into() } else { self.whose(o) }, self.named(t)), o == q && p != q)
    }
    /// Everything of q's that counters this spell of p's.
    fn answers(&self, q: u8, p: u8, v: &View) -> Vec<Action> {
        // --- permits
        let h = &self.pl[q as usize].hand;
        let mut seen: Vec<CardId> = vec![];
        let mut out: Vec<Action> = vec![];
        for (k, &c) in h.iter().enumerate() {
            let d = self.def(c);
            // --- sets
            if d.cost.x > 0 && (!self.only_snatch || d.r.banishes) && !seen.contains(&c) && !(self.pl[p as usize].veiled && d.colors & 6 != 0) { seen.push(c); out.extend(self.counter_xs(q, v, k).into_iter().map(|x| Action::Cast(From::Hand(k), x))); continue }
            if seen.contains(&c) || self.only_snatch && (d.r.snatch.is_none() || d.r.stutters) && !d.r.banishes || self.pl[p as usize].veiled && d.colors & 6 != 0 || !d.r.spell.iter().any(|x| matches!(x, Fx::Counter { f, .. } if self.fits(f, v, q, 0))) && !d.r.snatch.as_ref().is_some_and(|f| self.fits(f, v, q, 0)) { continue }
            seen.push(c);
            if self.legal(q, Action::Cast(From::Hand(k), 0)) && (!d.r.gift_counter || self.first_counter(&d.r, q, v)) { out.push(Action::Cast(From::Hand(k), 0)) }
            // --- named
            if d.r.counter_modes > 0 { out.extend((d.r.counter_modes..=d.r.or_modes.len() as i32).map(|x| Action::Cast(From::Hand(k), x)).filter(|&a| self.legal(q, a))) }
            if d.r.gift_counter && self.legal(q, Action::Cast(From::Hand(k), 1)) || self.other_way(q, k) { out.push(Action::Cast(From::Hand(k), 1)) }
        }
        // --- staples
        if self.any.arms { for a in self.repel_casts(q, v) { if !out.contains(&a) { out.push(a) } } }
        if !self.only_snatch { out.extend(self.counter_abilities(q, v)) }
        out
    }
    /// The person may counter p's spell. None: it goes on to the next player; else whether it is countered for good.
    pub(super) fn human_counter(&mut self, q: u8, p: u8, card: CardId, x: i32, v: &View) -> Option<bool> {
        for _ in 0..20 {
            let (title, direct) = self.told(q, p, card, x);
            let a = self.human_answer(q, &title, Some(card), direct, |g| g.answers(q, p, v), |g, _| {
                let counter = |c: CardId| g.def(c).r.spell.iter().find_map(|f| match f { Fx::Counter { answer, .. } => Some(*answer), _ => None });
                let back = |of: bool| of && v.types & INSTANT != 0 && counter(card).is_some();
                let wants = |b: bool| if b { g.wants_back(q) } else { g.wants_counter(q, p, card, x) };
                if let Some(h) = g.counterspell(q, p, v) {
                    let k = g.pl[q as usize].hand[h];
                    if !(g.pl[p as usize].veiled && g.def(k).colors & 6 != 0) && wants(back(counter(k) == Some(true))) { return Action::Cast(From::Hand(h), g.counter_way(q, p, v, h)) }
                }
                g.counter_ability(q, p, v).filter(|_| wants(back(true))).unwrap_or(Action::Pass)
            })?;
            say!(self, "  {} responds:", self.name(q));
            let Action::Cast(From::Hand(h), way) = a else {
                let (price, by) = (self.price(a), self.source_card(a));
                self.struck = false;
                self.act(q, a);
                if self.over || !self.pl[q as usize].alive { return None }
                // --- staples
                if self.casts_engraved(a) && !self.struck { continue }
                if self.buys_off(p, price, by) { continue }
                return Some(true)
            };
            let k = self.pl[q as usize].hand[h];
            self.act(q, a);
            if self.over || !self.pl[q as usize].alive { return None }
            // --- staples (any instant, for Hullbreaker Horror's trigger)
            if self.any.arms { if self.arms.repelled.is_some() { return Some(true) } if self.only_casts(k) { continue } }
            if !self.fizzled && self.veil_answers(p, k) { continue }
            if !self.fizzled && self.summer_answers(p) { return Some(false) }
            if !self.fizzled && !self.pays_off(q, k, p, way) { return Some(true) }
        }
        None
    }
    /// The person's own spell was just countered (`by`): something that takes the counterspell's effect away?
    pub(super) fn human_shields(&mut self, p: u8, by: CardId, a: Action) -> bool {
        let top = self.stack.last().filter(|s| s.ctrl == p).map(|s| s.card);
        let title = format!("{} counters {}", self.def(by).name, top.map_or("your spell".into(), |c| format!("your {}", self.def(c).name)));
        self.human_answer(p, &title, Some(by), true, |_| vec![a], |_, _| a).is_some()
    }
    /// The person may copy or turn the spell on top of the stack.
    pub(super) fn human_copies(&mut self, q: u8) {
        for _ in 0..10 {
            let Some(top) = self.stack.last().copied() else { return };
            let (title, direct) = self.told(q, top.ctrl, top.card, top.x);
            let Some(a) = self.human_answer(q, &title, Some(top.card), direct, |g| {
                let mut v = g.copiers(q);
                // (the pilot tries a second cost, if there is one or not)
                v.retain(|a| !matches!(*a, Action::Cast(f, 1) if plain(g, q, f)));
                v
            }, |g, acts| g.best_copy(q, &top, acts[1..].to_vec()).unwrap_or(Action::Pass)) else { return };
            if top.ctrl != q { say!(self, " {} in response:", self.name(q)) }
            self.act(q, a);
        }
    }

    // ---- one's own spell
    /// A spell with split second is on the stack: no spells, and no abilities but for mana.
    pub(super) fn split_second(&self) -> bool { self.stack.iter().any(|s| self.def(s.card).r.split_second || /* --- named7 */ self.any.named && self.splits(s)) }
    /// p's spell is on top of the stack. `waits`: so are the triggers of its cast (in `queue`), above it; else they are done and the spell
    /// itself is next. `goes`: it will resolve (it wasn't countered). `aimed`: its target was chosen as it was cast.
    /// A person may respond to it; a pilot whose creature its own Loki is about to untap uses it first.
    pub(crate) fn own_window(&mut self, p: u8, waits: bool, goes: bool, aimed: bool) {
        if self.depth > 0 || self.over || waits && self.queue.is_empty() || self.split_second() { return }
        let asks = self.is_human(p);
        if !asks && (!waits || self.active != p || self.person() == Some(p) || (!self.any.aims || !self.seizes(p)) && !(self.any.burn && self.untaps_itself(p))) { return }
        let below = if waits { std::mem::take(&mut self.queue) } else { vec![] };
        let (sacked, fizzled) = (self.sacked.clone(), self.fizzled);
        for _ in 0..20 {
            if self.over || !self.pl[p as usize].alive { break }
            let a = if asks { self.own_answer(p, &below, waits, goes, aimed) } else {
                let of = self.used_first(p, &below).0;
                self.best_first(p, &of, &below, goes, aimed)
            };
            let Some(a) = a else { break };
            say!(self, " {} in response:", self.name(p));
            let before = self.stamp(p);
            self.act(p, a);
            if self.stamp(p) == before { break }
        }
        (self.sacked, self.fizzled) = (sacked, fizzled);
        self.queue.splice(0..0, below);
        // (`settle`, which comes next, asks again between them)
        if asks && waits { self.between = Some((p, goes, aimed)) }
    }
    /// The person's own trigger is next that makes everybody sacrifice (Fleshbag Marauder): what goes anyway can be used first. Was anything done?
    pub(super) fn before_edict(&mut self) -> bool {
        let Some(p) = self.person() else { return false };
        let first = &self.queue[0];
        let fx = &self.def(first.src.card).r.trig[first.idx as usize].fx;
        if first.ctrl != p || self.over || self.skips(p) || self.split_second() || !self.bf.iter().any(|m| m.ctrl == p && m.types & CREATURE != 0) { return false }
        if !fx.iter().any(|f| matches!(f, Fx::Sacrifice { who: Sel::Players, .. })) { return false }
        let card = first.src.card;
        let below = std::mem::take(&mut self.queue);
        let title = format!("{}'s trigger is on the stack: respond first?", self.def(card).name.split(',').next().unwrap_or(""));
        let a = self.human_act(p, When::Respond, &title, Some(card), |g| g.actions(p, true), |_, _| Action::Pass);
        if let Some(a) = a.filter(|_| !self.over) {
            say!(self, " {} in response:", self.name(p));
            self.act(p, a);
        }
        self.queue.splice(0..0, below);
        a.is_some()
    }
    /// A trigger of p's cast (`last`: whose, which) has resolved and others wait: the window again. With "Hold priority" not between equal ones,
    /// unless something would be untapped once more.
    pub(super) fn next_window(&mut self, (p, goes, aimed): (u8, bool, bool), last: (CardId, u8)) {
        let alike = self.queue.first().is_some_and(|q| (q.src.card, q.idx) == last);
        if self.pl[p as usize].alive && (!alike || !self.used_first(p, &self.queue).0.is_empty()) { self.own_window(p, true, goes, aimed) }
        self.between = None;
    }
    fn own_answer(&mut self, p: u8, below: &[Pending], waits: bool, goes: bool, aimed: bool) -> Option<Action> {
        if self.skips(p) { return None }
        // what a play here is good for: something is untapped after it, or goes anyway
        let ((mut keen, wakes), gone) = if waits { (self.used_first(p, below), None) } else { self.last_moment(p, aimed) };
        if let Some((id, _)) = &gone { for a in self.last_uses(p, &[*id]) { if !keen.contains(&a) { keen.push(a) } } }
        let holds = self.human.as_ref().is_some_and(|h| h.hold);
        if keen.is_empty() && !holds { return None }
        let top = *self.stack.last()?;
        let title = self.own_title(p, &top, below, wakes, gone);
        let first = keen.clone();
        self.human_act(p, When::Respond, &title, Some(top.card), |g| {
            let mut v = first;
            for a in g.actions(p, true) { if !v.contains(&a) { v.push(a) } }
            v
        }, |g, acts| { let v: Vec<Action> = keen.into_iter().filter(|a| acts.contains(a)).collect(); g.best_first(p, &v, below, goes, aimed).unwrap_or(Action::Pass) })
    }
    /// "Loki's trigger will untap Humble Defector: respond first?"
    fn own_title(&self, p: u8, top: &OnStack, below: &[Pending], wakes: Option<u32>, gone: Option<(u32, String)>) -> String {
        let spell = self.def(top.card).name.as_str();
        let what = if let Some((_, how)) = gone { format!("Your {spell} will {how}") }
        else if below.is_empty() { wakes.map_or(format!("Your {spell} is on the stack"), |id| format!("Your {spell} will untap {}", self.named(id))) }
        else {
            let short = |c: CardId| self.def(c).name.split(',').next().unwrap_or("");
            let prey = top.target.and_then(|t| self.idx(t)).filter(|&i| self.bf[i].types & CREATURE != 0);
            let thief = below.iter().find(|q| q.ctrl == p && matches!(self.def(q.src.card).r.trig.get(q.idx as usize).and_then(|t| t.fx.first()), Some(Fx::Seize)));
            match (thief, prey) {
                (Some(q), Some(i)) if self.bf[i].ctrl != p => format!("{}'s trigger will take {}", short(q.src.card), self.def(self.bf[i].card).name),
                (Some(q), Some(i)) if self.active == p => format!("{}'s trigger will untap {}", short(q.src.card), self.def(self.bf[i].card).name),
                _ => {
                    let mut n: Vec<&str> = vec![];
                    for q in below { let s = short(q.src.card); if !n.contains(&s) { n.push(s) } }
                    match (&n[..], wakes) {
                        ([one], Some(id)) => format!("{one}'s trigger will untap {}", self.named(id)),
                        ([one], None) => format!("{one}'s trigger is on the stack"),
                        _ => format!("Triggers of {} are on the stack", n.join(", ")),
                    }
                }
            }
        };
        format!("{what}: respond first?")
    }
    /// On a copy: the triggers that wait happen, then (`goes`) the spell on top of the stack resolves.
    fn carry_on(&mut self, below: &[Pending], goes: bool, aimed: bool) {
        self.queue.extend(below.iter().cloned());
        self.settle();
        if !goes || self.over { return }
        let Some(s) = self.stack.pop() else { return };
        self.force = s.target;
        if aimed {
            if !self.still_aimed(s.ctrl, s.card) { self.force = None; return self.settle() }
            self.lone = s.target.map(|t| (s.card, t));
        }
        let aura = self.force.is_some() && self.def(s.card).r.equip.as_ref().is_some_and(|q| q.aura.is_some());
        if aura { self.aura_to = self.force.take() }
        self.resolve_spell_inner(s.ctrl, s.card, s.x, false);
        (self.force, self.lone) = (None, None);
        if aura { self.aura_to = None }
        self.settle();
    }
    /// The {T} abilities of p's permanents that can be used now although what waits untaps them again, and the first of these permanents.
    fn used_first(&self, p: u8, below: &[Pending]) -> (Vec<Action>, Option<u32>) { self.untapped_by(p, None, |g| g.carry_on(below, false, false)) }
    fn untapped_by(&self, p: u8, only: Option<u32>, then: impl Fn(&mut Game)) -> (Vec<Action>, Option<u32>) {
        let mut v: Vec<(u32, Action)> = self.actions(p, true).into_iter().filter_map(|a| match a {
            Action::Ability(id, k, _) if only.is_none_or(|t| t == id) && self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| a.tap && !a.sac) => Some((id, a)),
            _ => None,
        }).collect();
        if v.is_empty() { return (vec![], None) }
        let mut g = self.probe();
        for x in &v { if let Some(i) = g.idx(x.0) { g.bf[i].tapped = true } }
        then(&mut g);
        v.retain(|x| g.idx(x.0).is_some_and(|i| g.bf[i].ctrl == p && !g.bf[i].tapped));
        (v.iter().map(|x| x.1).collect(), v.first().map(|x| x.0))
    }
    /// The spell is next: does it untap its target, a permanent of p's (its abilities then), or take it away (and how)?
    #[allow(clippy::type_complexity)]
    fn last_moment(&self, p: u8, aimed: bool) -> ((Vec<Action>, Option<u32>), Option<(u32, String)>) {
        let none = ((vec![], None), None);
        let Some(t) = self.stack.last().and_then(|s| s.target).filter(|_| aimed) else { return none };
        let Some(i) = self.idx(t).filter(|&i| self.bf[i].ctrl == p) else { return none };
        let (card, owner, creature) = (self.bf[i].real(), self.bf[i].owner, self.bf[i].types & CREATURE != 0);
        let mut g = self.probe();
        g.parted = Some((t, None));
        g.carry_on(&[], true, true);
        if g.over { return none }
        let it = self.named(t);
        let library = if owner == p { "your library" } else { "its owner's library" };
        let home = |g: &Game| g.at_home(owner).any(|x| x.1 == card);
        let gone = match (g.idx(t), g.parted.and_then(|x| x.1)) {
            (Some(i), _) if g.bf[i].ctrl == p => return (self.untapped_by(p, Some(t), |g| g.carry_on(&[], true, true)), None),
            (Some(_), _) => format!("give {it} away"),
            // (a commander that dies does die; from elsewhere it goes there instead)
            (None, Some(how)) if !matches!(how, How::Destroy | How::Sacrifice) && home(&g) && !home(self) => format!("send {it} to the command zone"),
            (None, Some(how)) => match how {
                How::Destroy if creature => format!("kill {it}"),
                How::Destroy => format!("destroy {it}"),
                How::Sacrifice => format!("make you sacrifice {it}"),
                How::Exile if g.bf.iter().any(|m| m.id >= self.next_id && m.owner == owner && m.real() == card) => format!("exile {it} and return it"),
                How::Exile | How::ExileUntil => format!("exile {it}"),
                How::Bounce => format!("return {it} to {}", if owner == p { "your hand" } else { "its owner's hand" }),
                How::Warp => format!("shuffle {it} into {library}"),
                How::TopOrBottom => format!("put {it} on the top or bottom of {library}"),
                How::Bottom => format!("put {it} on the bottom of {library}"),
                How::Third => format!("put {it} third from the top of {library}"),
                How::Top => format!("put {it} on top of {library}"),
                How::Tuck => format!("shuffle {it} into {library}"),
            },
            // (phased out)
            (None, None) => format!("make {it} phase out"),
        };
        (none.0, Some((t, gone)))
    }
    /// The play of these that is best made before the rest happens, if it gains something. What is untapped then is taken to be used in any case:
    /// the question is once or twice, not whether to give up a Humble Defector at all.
    fn best_first(&self, p: u8, acts: &[Action], below: &[Pending], goes: bool, aimed: bool) -> Option<Action> {
        if acts.is_empty() { return None }
        let w = self.weights(p);
        let once = |a: Action, k: u64| {
            let mut g = self.probe();
            g.rng.0 ^= k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            g.act(p, a);
            g.carry_on(below, goes, aimed);
            let again = acts.iter().take(4).filter(|&&a| matches!(a, Action::Ability(id, ..) if g.idx(id).is_some()) && !g.over && g.legal(p, a)).map(|&a| { let mut h = g.probe(); h.act(p, a); h.settle(); h.score(p, &w) });
            let again = again.reduce(f32::max);
            if a == Action::Pass { again.unwrap_or_else(|| g.score(p, &w)) } else { again.unwrap_or(f32::MIN).max(g.score(p, &w)) }
        };
        // (what is drawn is chance: the mean of several draws)
        let after = |a: Action| (0..DRAWS).map(|k| once(a, k)).sum::<f32>() / DRAWS as f32;
        let base = after(Action::Pass);
        let best = acts.iter().take(16).map(|&a| (after(a), a)).max_by(|a, b| a.0.total_cmp(&b.0))?;
        (best.0 > base + 0.05).then_some(best.1)
    }

    // ---- what is about to go
    /// These permanents are about to go (`doom`: how, None: something else): the person's window, if some are theirs.
    pub(super) fn human_wipe(&mut self, me: u8, ids: &[u32], how: Option<How>, kill: &dyn Fn(&mut Game)) {
        let Some(q) = self.person().filter(|&q| q != me) else { return };
        let mine: Vec<u32> = ids.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].ctrl == q)).collect();
        if mine.is_empty() { return }
        (self.doom, self.sweep) = (how, true);
        self.human_rescue(q, &mine, Some(kill));
        (self.doom, self.sweep) = (None, false);
    }
    /// Asked about these already, or not worth a question.
    pub(super) fn heed(&mut self, ids: &[u32]) { if let Some(h) = &mut self.human { h.heard = ids.to_vec() } }
    /// q's permanents are the target of something harmful, or about to go: everything at hand that saves them or still uses them.
    pub(super) fn human_rescue(&mut self, q: u8, ids: &[u32], kill: Option<&dyn Fn(&mut Game)>) {
        let Some(by) = self.human.as_ref().map(|h| h.by) else { return };
        if kill.is_none() && self.human.as_mut().is_some_and(|h| std::mem::take(&mut h.heard) == ids) { return }
        // (a target given to the spell that is resolving isn't one for the answer)
        let snatch = std::mem::take(&mut self.snatch);
        let (force, doom, hurt, sweep, src_of, by_spell, by_colors) = (self.force.take(), self.doom, self.hurt, self.sweep, self.src_of, self.by_spell, self.by_colors);
        for _ in 0..20 {
            let left: Vec<u32> = ids.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].ctrl == q && !(doom == Some(How::Destroy) && self.bf[i].kw & INDESTRUCTIBLE != 0))).collect();
            if left.is_empty() || self.over { break }
            let who = by.map_or("Something".into(), |(c, p)| format!("{}{}", if p == q { "Your ".into() } else { self.whose(p) }, self.def(c).name));
            let title = match doom {
                Some(How::Bounce) => format!("{who} would return {} to hand", self.listed(&left)),
                Some(h) => format!("{who} would {} {}", match h { How::Destroy => "destroy", How::Exile | How::ExileUntil => "exile", How::Sacrifice => "make you sacrifice", _ => "take away" }, self.listed(&left)),
                None if snatch => format!("{who} would take {} for the turn", self.listed(&left)),
                None => format!("{who} is aimed at {}", self.listed(&left)),
            };
            let Some(a) = self.human_answer(q, &title, by.map(|b| b.0), true, |g| g.rescues(q, &left), |g, acts| g.best_rescue(q, &left, &acts[1..], kill)) else { break };
            let was: Vec<(bool, u64)> = left.iter().map(|&x| self.idx(x).map_or((false, 0), |i| (true, self.bf[i].kw))).collect();
            // (one that gets out of the way of a sweeper leaves the others)
            let one = sweep && matches!(a, Action::Ability(s, k, _) if self.idx(s).and_then(|i| self.act_at(i, k)).is_some_and(|b| left.iter().any(|&x| self.lifts(q, s, b, x))));
            let sac = one || self.is_last_use(a);
            let before = self.stamp(q);
            self.rescue(q, a, &left);
            (self.doom, self.hurt, self.sweep, self.src_of, self.by_spell, self.by_colors) = (doom, hurt, sweep, src_of, by_spell, by_colors);
            // saved (or some of them): enough. After a sacrifice there may be more to use
            let now: Vec<(bool, u64)> = left.iter().map(|&x| self.idx(x).map_or((false, 0), |i| (true, self.bf[i].kw))).collect();
            let safe = self.any.voltron && left.iter().all(|&x| self.idx(x).map_or(true, |i| self.is_safe(i)));
            if !sac && now != was || safe || self.pl[q as usize].veiled || self.stamp(q) == before { break }
        }
        (self.force, self.snatch) = (force, snatch);
        if kill.is_some() && !sweep { self.heed(ids) }
        if let Some(h) = &mut self.human { h.by = by }
    }
    /// Has a play of q's done anything? If not, the same question isn't asked again.
    fn stamp(&self, q: u8) -> (u32, usize, usize, usize, usize, i32, i32, [i32; 6]) {
        let p = &self.pl[q as usize];
        (self.next_id, self.bf.len(), self.bf.iter().filter(|m| m.tapped).count(), p.hand.len(), p.gy.len(), p.life, p.energy, p.pool)
    }
    /// One of the plays of `last_uses` (a sacrifice or an ability of what goes), not one that saves it as a whole.
    fn is_last_use(&self, a: Action) -> bool {
        // (Sephiroth's return from the graveyard is one too)
        if self.rises(a) { return true }
        let Action::Ability(id, k, _) = a else { return false };
        !self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| matches!(a.fx.first(), Some(Fx::Blink | Fx::BounceOwn { .. } | Fx::Remove { how: How::Bounce, .. } | Fx::Shelter { .. })) || Game::steps_out(a))
    }
    fn worth_most(&self, ids: &[u32]) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = ids.iter().filter_map(|&x| Some((self.perm_value(self.idx(x)?), x))).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.into_iter().map(|x| x.1).collect()
    }
    fn flickers(&self, card: CardId) -> bool { self.def(card).r.spell.iter().any(|x| matches!(x, Fx::Flicker { .. })) }
    fn whisks(&self, card: CardId) -> bool { matches!(self.def(card).r.spell.first(), Some(Fx::SuspendTarget { .. } | Fx::Ricochet { .. })) || matches!(self.def(card).r.spell.first(), Some(Fx::Aim { fx, .. }) if matches!(fx[..], [Fx::Remove { how: How::Bounce, .. }])) }
    pub(super) fn exchanges(&self, card: CardId) -> bool { self.def(card).r.before_end && self.def(card).r.spell.iter().any(|x| matches!(x, Fx::MassPolymorph { .. })) }
    /// Does ability `a` of q's permanent s take permanent x of q's off the battlefield, to come back or to hand?
    fn lifts(&self, q: u8, s: u32, a: &Act, x: u32) -> bool {
        let Some(i) = self.idx(x) else { return false };
        let m = &self.bf[i];
        if self.def(m.real()).token || m.copy { return false }
        let own = s == x;
        // (back to hand is no way out of being returned to hand)
        let hand = !(self.sweep && self.doom == Some(How::Bounce));
        match a.fx.first() {
            Some(Fx::Blink) => own,
            // --- named
            _ if Game::steps_out(a) => own,
            Some(Fx::Remove { how: How::Bounce, to: Sel::Src }) => own && hand,
            Some(Fx::BounceOwn { f }) => !own && hand && self.fits(f, &self.view(i), q, s),
            Some(Fx::Remove { how: How::Bounce, to: Sel::Target(f) }) => !own && hand && a.sac && self.targetable(i, q) && self.fits(f, &self.view(i), q, s),
            _ => false,
        }
    }
    fn rescues(&self, q: u8, ids: &[u32]) -> Vec<Action> {
        let mut out = self.last_uses(q, ids);
        // (protection from an ability is for what is aimed at: `sheltered`, below)
        out.retain(|a| !matches!(a, Action::Ability(id, k, _) if self.idx(*id).and_then(|i| self.act_at(i, *k)).is_some_and(|a| matches!(a.fx.first(), Some(Fx::Shelter { .. })))));
        let h = &self.pl[q as usize].hand;
        if self.doom == Some(How::Destroy) && ids.iter().any(|&x| self.idx(x).is_some_and(|i| self.bf[i].types & CREATURE != 0 && !self.def(self.bf[i].card).token && self.bf[i].kw & INDESTRUCTIBLE == 0)) {
            out.extend(self.rebounders(q).into_iter().map(|k| Action::Cast(From::Hand(k), 0)));
        }
        let real = |i: usize| !self.def(self.bf[i].real()).token && !self.bf[i].copy;
        for (k, &c) in h.iter().enumerate() {
            let fits = |later: bool| self.def(c).r.spell.iter().any(|x| matches!(x, Fx::Flicker { f, later: l, .. } if (*l || !later) && ids.iter().any(|&x| self.idx(x).is_some_and(|i| real(i) && self.targetable(i, q) && self.fits(f, &self.view(i), q, 0)))));
            if self.def(c).types & INSTANT != 0 && fits(self.sweep) && self.legal(q, Action::Cast(From::Hand(k), 0)) { out.push(Action::Cast(From::Hand(k), 0)) }
        }
        // back to hand, or suspended (Unsummon, Suspend)
        if self.doom != Some(How::Bounce) {
            let mut at: Vec<usize> = ids.iter().flat_map(|&x| self.whiskers(q, x)).map(|x| x.0).collect();
            at.sort();
            at.dedup();
            out.extend(at.into_iter().map(|k| Action::Cast(From::Hand(k), 0)));
        }
        // an ability that takes it out of the way (of a sweeper: one of them)
        for m in self.bf.iter().filter(|m| m.ctrl == q && !m.blank) {
            for (k, a) in self.def(m.card).r.act.iter().enumerate() {
                // (what goes with the others and can be sacrificed for this is among the last uses)
                let there = |a: &Action| matches!(*a, Action::Ability(x, j, _) if x == m.id && j == k as u8);
                if !out.iter().any(there) && ids.iter().any(|&x| self.lifts(q, m.id, a, x)) && self.legal(q, Action::Ability(m.id, k as u8, 0)) { out.push(Action::Ability(m.id, k as u8, 0)) }
            }
        }
        // all creatures exchanged for new ones (Synthetic Destiny)
        if ids.iter().any(|&x| self.idx(x).is_some_and(|i| self.bf[i].types & CREATURE != 0)) {
            out.extend((0..h.len()).filter(|&k| self.exchanges(h[k])).map(|k| Action::Cast(From::Hand(k), 0)).filter(|&a| self.legal(q, a)));
        }
        // rather gone than somebody else's
        if let (true, &[id]) = (self.for_good, ids) { out.extend(self.deniers(q, id)) }
        // --- hermes
        if self.any.mirror { out.extend(self.mirror_ready(q).map(|x| x.0)) }
        if let ([id], false, true) = (ids, self.sweep, self.any.wear) { out.extend(self.sheltered(*id, true).map(|x| x.0)) }
        out.extend(self.perches(q));
        // what protects: each card for everything if it covers everything, else for each of the best
        let dark = self.aiming || self.by_spell && self.by_colors & 6 != 0;
        for k in self.protectors(q) {
            let r = &self.def(h[k]).r;
            let own = r.protect.0 & !(INDESTRUCTIBLE | LIFELINK) != 0 || r.protect_counters > 0;
            for x in self.worth_most(ids).into_iter().filter(|&x| {
                let i = self.idx(x).unwrap();
                (own || self.doom == Some(How::Destroy)) && self.saves(h[k], i) && (r.veil.is_empty() || dark && !self.sweep && self.bf[i].types & CREATURE != 0)
                    && r.protect_f.as_ref().map_or(true, |f| self.fits(f, &self.view(i), q, 0))
            }).take(if r.protect_all || r.protect_perms || !r.veil.is_empty() { 1 } else { 6 }) { out.push(Action::Protect(k, x)) }
        }
        // an Aura that finds the answer, or is it
        if self.any.voltron { for &x in ids { for k in self.finders(q, self.idx(x).unwrap()) { out.push(Action::Protect(k, x)) } } }
        // (two copies of a card are one choice)
        let first = |k: usize| h.iter().position(|&c| c == h[k]).unwrap();
        let mut seen: Vec<Action> = vec![];
        out.retain(|a| {
            let a = match *a { Action::Cast(From::Hand(k), x) => Action::Cast(From::Hand(first(k)), x), Action::Protect(k, x) => Action::Protect(first(k), x), a => a };
            let new = !seen.contains(&a);
            seen.push(a);
            new
        });
        out
    }
    /// What the pilot does: a sacrifice or an ability if that gains something, else the first thing that saves the best of them.
    fn best_rescue(&self, q: u8, ids: &[u32], acts: &[Action], kill: Option<&dyn Fn(&mut Game)>) -> Action {
        // --- staples
        if self.any.staples { if let Some(a) = self.guard_pick(q, ids, kill).filter(|a| acts.contains(a)) { return a } }
        let uses: Vec<Action> = acts.iter().copied().filter(|&a| self.is_last_use(a)).collect();
        if let Some(a) = kill.filter(|_| !uses.is_empty()).and_then(|k| self.last_use(q, ids, k, uses)) { return a }
        // (Perch Protection: only against many)
        if let (Some(k), Some(&a)) = (kill, acts.iter().find(|a| self.perches(q).contains(a))) {
            let w = self.weights(q);
            let after = |a: Option<Action>| { let mut g = self.probe(); if let Some(a) = a { g.act(q, a) } k(&mut g); g.settle(); g.score(q, &w) };
            if after(Some(a)) > after(None) + 0.5 { return a }
        }
        let best = self.worth_most(ids)[0];
        let value = self.perm_value(self.idx(best).unwrap());
        if self.any.voltron {
            // Mother of Runes first, if nothing falls off
            if let Some((a, _)) = self.sheltered(best, false).filter(|x| value >= 5.0 && acts.contains(&x.0)) { return a }
            let can: Vec<usize> = self.finders(q, self.idx(best).unwrap()).into_iter().filter(|&k| acts.contains(&Action::Protect(k, best))).collect();
            if let Some(k) = self.best_finder(q, best, &can) { return Action::Protect(k, best) }
        }
        for &a in acts.iter().filter(|&&a| !self.is_last_use(a) && !(matches!(a, Action::Cast(..)) && self.perches(q).contains(&a))) {
            let ok = match a {
                Action::Protect(_, x) => x == best && value >= 5.0,
                Action::Cast(From::Hand(k), _) if self.flickers(self.pl[q as usize].hand[k]) => if self.sweep { ids.iter().filter_map(|&x| self.idx(x)).map(|i| self.perm_value(i)).sum::<f32>() >= 6.0 } else { value >= 5.0 },
                Action::Cast(From::Hand(k), _) if self.whisks(self.pl[q as usize].hand[k]) => !self.stays_away(self.idx(best).unwrap()) && self.whiskers(q, best).iter().any(|x| x.0 == k && value >= if x.1 > 0 { 7.0 } else { 5.0 }),
                Action::Cast(From::Hand(k), _) if self.exchanges(self.pl[q as usize].hand[k]) => if self.sweep { kill.is_some_and(|f| self.exchange_gains(q, a, f)) } else { self.destined(q, best).is_some() },
                // --- hermes
                Action::Cast(..) if self.mirrors(q, a) => match (kill, self.doom) {
                    (Some(k), _) => self.mirror_answer(q, k).is_some(),
                    (None, Some(how)) => self.mirror_answer(q, &|g| if let Some(i) = g.idx(best) { g.go(i, how) }).is_some(),
                    _ => false,
                },
                Action::Cast(..) if self.for_good && kill.is_some_and(|k| self.denial(q, best, k) == Some(a)) => true,
                Action::Cast(..) => ids.iter().any(|&x| self.worth_rebound(q, x, a)),
                // (from a sweeper only the best is worth it, as for the pilot)
                Action::Ability(id, k, _) if self.sweep => value >= 5.0 && self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| self.lifts(q, id, a, best)),
                Action::Ability(id, ..) => id == best || value >= 6.0,
                _ => false,
            };
            if ok { return a }
        }
        Action::Pass
    }
    fn rescue(&mut self, q: u8, a: Action, ids: &[u32]) {
        let best = self.worth_most(ids)[0];
        // (what an Aura then searches for, and the colour: the hints know what it is about)
        self.peril = self.src_of.map(|s| (if let Action::Protect(_, x) = a { x } else { best }, s));
        self.rescue_with(q, a, ids, best);
        self.peril = None;
    }
    fn rescue_with(&mut self, q: u8, a: Action, ids: &[u32], best: u32) {
        match a {
            // --- staples
            _ if self.any.staples && self.rescuers(q).contains(&a) => { say!(self, "  {} responds:", self.name(q)); self.guard_act(q, a, best) }
            Action::Protect(..) => self.act(q, a),
            Action::Cast(From::Hand(k), 1) if self.def(self.pl[q as usize].hand[k]).r.spell.iter().any(|x| matches!(x, Fx::Perch)) => { say!(self, "  {} responds:", self.name(q)); self.act(q, a) }
            Action::Cast(From::Hand(k), _) if self.flickers(self.pl[q as usize].hand[k]) => if self.sweep { self.aside(q, k, ids) } else { self.flick_out(q, k, best); },
            Action::Cast(From::Hand(k), _) if self.whisks(self.pl[q as usize].hand[k]) => {
                let of: Vec<usize> = ids.iter().filter(|&&x| self.whiskers(q, x).iter().any(|w| w.0 == k)).filter_map(|&x| self.idx(x)).collect();
                let i = if of.len() == 1 { Some(of[0]) } else { self.choose_perm(q, "Which one gets out of the way?", None, false, |_| of.clone(), |g| of.iter().copied().max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))) };
                if let Some(i) = i { let id = self.bf[i].id; self.whisk(q, k, id) }
            }
            Action::Cast(From::Hand(k), _) if self.exchanges(self.pl[q as usize].hand[k]) => { say!(self, "  {} responds:", self.name(q)); self.act(q, a) }
            // --- staples
            Action::Cast(From::Hand(k), _) if matches!(self.def(self.pl[q as usize].hand[k]).r.spell.first(), Some(Fx::Shelter { .. })) => { self.shelter(best, true); }
            // --- hermes
            Action::Cast(..) if self.mirrors(q, a) => { say!(self, "  {} responds:", self.name(q)); self.mirror_at(q, a, None) }
            Action::Cast(..) if self.for_good && self.deniers(q, best).contains(&a) => { say!(self, "  {} responds:", self.name(q)); self.deny(q, best, a) }
            Action::Cast(..) => {
                // the one that comes back
                let of: Vec<usize> = ids.iter().filter_map(|&x| self.idx(x)).filter(|&i| self.bf[i].types & CREATURE != 0 && !self.def(self.bf[i].card).token).collect();
                let Some(i) = self.choose_perm(q, "Which one comes back?", None, false, |_| of.clone(), |g| of.iter().copied().max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))) else { return };
                say!(self, "  {} responds:", self.name(q));
                self.aim = Some(self.bf[i].id);
                self.act(q, a);
                self.aim = None;
            }
            Action::Ability(s, k, _) => {
                let ab = self.idx(s).and_then(|i| self.act_at(i, k)).unwrap();
                match ab.fx.first() {
                    Some(Fx::BounceOwn { .. } | Fx::Remove { how: How::Bounce, to: Sel::Target(_) }) if ids.iter().any(|&x| self.lifts(q, s, ab, x)) => {
                        let of: Vec<usize> = ids.iter().filter(|&&x| self.lifts(q, s, ab, x)).filter_map(|&x| self.idx(x)).collect();
                        let i = if of.len() == 1 { Some(of[0]) } else { self.choose_perm(q, "Which one gets out of the way?", None, false, |_| of.clone(), |g| of.iter().copied().max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))) };
                        if let Some(i) = i.filter(|_| !self.over) { let id = self.bf[i].id; self.bounce_with(q, s, ab, id) }
                    }
                    Some(Fx::Shelter { .. }) => { self.shelter(best, true); }
                    _ => {
                        say!(self, "  {} responds:", self.name(q));
                        self.dying = ids.to_vec();
                        self.act(q, a);
                        self.dying.clear();
                    }
                }
            }
            _ => self.act(q, a),
        }
    }

    // ---- combos
    /// The person's answers to a combo: (play, the piece it takes away). Tried out, like the pilots do.
    fn breakers(&self, q: u8, p: u8, ids: &[u32]) -> Vec<(Action, u32)> {
        let mut out = vec![];
        for a in self.actions(q, true) {
            if matches!(a, Action::Combo(_) | Action::Loop) { continue }
            for &id in ids {
                if !self.idx(id).is_some_and(|i| self.targetable(i, q) || self.any.vren && self.dress(q) == Some(a)) { continue }
                let mut g = self.probe();
                if let Action::Cast(..) = a { g.aim = Some(id) } else { g.force = Some(id) }
                g.act(q, a);
                if !g.idx(id).map_or(false, |i| g.bf[i].ctrl == p && !g.bf[i].blank) { out.push((a, id)) }
            }
        }
        out
    }
    pub(super) fn human_breaks(&mut self, q: u8, p: u8, ids: &[u32], wants: &dyn Fn(&Game, u8) -> bool) -> bool {
        let title = format!("{} goes for a combo with {}", self.name(p), self.listed(ids));
        let about = ids.first().and_then(|&x| self.idx(x)).map(|i| self.bf[i].card);
        // a loop comes by here every round: a no counts for the turn
        if self.human.as_ref().is_some_and(|h| h.let_go.contains(&(self.turn, title.clone()))) { return false }
        for _ in 0..10 {
            let all = if self.over || self.deaf(q) { return false } else { self.breakers(q, p, ids) };
            let mut acts: Vec<Action> = vec![];
            for x in &all { if !acts.contains(&x.0) { acts.push(x.0) } }
            let asked = !acts.is_empty();
            let Some(a) = self.human_answer(q, &title, about, true, |_| acts, |g, acts| if wants(g, q) { acts[1..].iter().copied().find(|a| matches!(a, Action::Cast(From::Hand(_), _))).unwrap_or(Action::Pass) } else { Action::Pass }) else {
                let turn = self.turn;
                if let Some(h) = self.human.as_mut().filter(|_| asked) { h.let_go.push((turn, title)) }
                return false;
            };
            let of: Vec<u32> = all.iter().filter(|x| x.0 == a).map(|x| x.1).collect();
            let i = self.choose_perm(q, "Which piece?", about, false, |g| of.iter().filter_map(|&x| g.idx(x)).collect(), |g| g.idx(of[0]));
            let Some(i) = i.filter(|_| !self.over) else { return false };
            let (id, tapped) = (self.bf[i].id, self.bf[i].tapped);
            say!(self, " {} in response:", self.name(q));
            if let Action::Cast(..) = a { self.aim = Some(id) } else { self.force = Some(id) }
            self.act(q, a);
            (self.aim, self.force) = (None, None);
            if self.idx(id).map_or(true, |i| self.bf[i].ctrl != p || self.bf[i].blank || self.bf[i].tapped && !tapped) { return true }
        }
        false
    }

    /// Of a person's choices (`Pass` first) those that a pilot would try: without every other X, sacrifice and target.
    fn brief(&self, q: u8, acts: &[Action]) -> Vec<Action> {
        let (all, few) = (self.actions(q, true), self.actions_of(q, true, false));
        acts[1..].iter().copied().filter(|a| few.contains(a) || !all.contains(a) || self.phase == Phase::Combat && self.for_combat(*a)).collect()
    }

    /// An ability that is meant for combat ("combat" in the data): the pilot looks at it only there.
    pub(crate) fn for_combat(&self, a: Action) -> bool { matches!(a, Action::Ability(id, k, _) if self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| a.fights())) }

    // ---- combat
    /// Does this play change the fight? (Tried on a copy: other players' creatures, the person's own fighters, a new blocker.)
    fn stirs(&self, q: u8, a: Action, blocks: Blocks) -> bool {
        match a {
            Action::Crew(id) => return self.idx(id).is_some_and(|i| {
                let m = Perm { types: self.bf[i].types | CREATURE, crewed: true, ..self.bf[i].clone() };
                self.bf.iter().any(|a| a.attacking == Some(q) && self.may_block(&m, a))
            }),
            Action::Protect(..) | Action::Cast(_, SNEAK) => return true,
            _ if blocks.is_some() && self.for_combat(a) => return true,
            _ => {}
        }
        let mut g = self.probe();
        g.act(q, a);
        g.settle();
        if g.over { return true }
        let fights = |m: &Perm| m.attacking.is_some() || blocks.is_some_and(|b| b.iter().any(|x| x.2.contains(&m.id)));
        self.bf.iter().filter(|m| m.types & CREATURE != 0).any(|m| {
            let n = g.idx(m.id).map(|i| &g.bf[i]);
            if m.ctrl != q { return n.map_or(true, |n| n.ctrl != m.ctrl || (n.p, n.t, n.dmg, n.kw) != (m.p, m.t, m.dmg, m.kw) || n.tapped != m.tapped) }
            // before blocks it is too early to make one's own bigger
            fights(m) && match n { None => blocks.is_some(), Some(n) => n.kw & !m.kw & if blocks.is_some() { !EVASION } else { !0 } != 0 || blocks.is_some() && (n.p, n.t) != (m.p, m.t) }
        }) || blocks.is_none() && self.bf.iter().any(|m| m.attacking == Some(q)) && g.bf.iter().any(|m| m.ctrl == q && m.types & CREATURE != 0 && !m.tapped && self.idx(m.id).is_none())
    }
    /// The person's instants in a fight: before and after blocks in their own, after blocks and from hand only in others'.
    pub fn human_tricks(&mut self, q: u8, blocks: Blocks) {
        let p = self.active;
        let part = q == p || self.bf.iter().any(|m| m.attacking == Some(q)) || self.any.aims && self.seizes(q);
        if self.depth > 0 || !part && blocks.is_none() { return }
        let when = if blocks.is_some() { "after blocks" } else { "before blocks" };
        for _ in 0..40 {
            if self.over || !self.bf.iter().any(|m| m.attacking.is_some()) { return }
            let title = if q == p { format!("Your attack, {when}") } else if part { format!("{} attacks you, {when}", self.name(p)) } else {
                let mut at: Vec<u8> = self.bf.iter().filter_map(|m| m.attacking).collect();
                at.sort();
                at.dedup();
                format!("{} attacks {}, {when}", self.name(p), at.iter().map(|&o| self.name(o)).collect::<Vec<_>>().join(" and "))
            };
            let a = self.human_act(q, When::Tricks, &title, None, |g| {
                let mut v = vec![];
                for a in g.tricks(q, blocks) { if !v.contains(&a) && !(blocks.is_some() && g.only_gives(a, EVASION)) { v.push(a) } }
                if q != p && part && blocks.is_none() { v.extend(g.crews(q)) }
                if v.iter().any(|&a| (part || g.from_hand_now(a)) && g.stirs(q, a, blocks)) || g.any.vren && g.dress_in_fight(q, blocks).is_some() { v } else { vec![] }
            }, |g, acts| g.dress_in_fight(q, blocks).filter(|a| acts.contains(a)).or_else(|| g.best_trick(q, blocks, g.brief(q, acts).into_iter().filter(|&a| !g.later_card(q, a) && !g.tribute_waits(q, a)
                // (the pilot keeps these for after blocks)
                && !(blocks.is_none() && (g.for_combat(a) || matches!(a, Action::Cast(f, x) if x == HALF || g.from_card(q, f).is_some_and(|c| g.def(c).r.trick))))).collect())).unwrap_or(Action::Pass));
            let Some(a) = a else { return };
            if q != p { say!(self, " {} during combat:", self.name(q)) }
            let before = self.stamp(q);
            self.act(q, a);
            if self.stamp(q) == before { return }
        }
    }
    /// Nothing but these keywords until end of turn (`!0`: nor anything else that ends with the turn).
    fn only_gives(&self, a: Action, kws: u64) -> bool {
        let fx = match a {
            Action::Ability(id, k, _) => self.idx(id).and_then(|i| self.act_at(i, k)).map(|a| &a.fx),
            Action::Cast(From::Hand(h), _) => self.pl[self.human.as_ref().map_or(0, |h| h.seat) as usize].hand.get(h).map(|&c| self.def(c)).filter(|d| d.types & (INSTANT | SORCERY) != 0).map(|d| &d.r.spell),
            _ => None,
        };
        let none = |n: &Num| matches!(n, Num::Lit(0));
        let gone = |p: &Num, t: &Num, kw: &Kw| kws == !0 || none(p) && none(t) && kw.0 & !kws == 0;
        fx.is_some_and(|l| !l.is_empty() && l.iter().all(|f| match f {
            // (what shrinks may kill)
            Fx::Pump { p, t: t @ Num::Lit(0..), kw, .. } | Fx::PumpAttacker { p, t: t @ Num::Lit(0..), kw, .. } => gone(p, t, kw),
            _ => false,
        }))
    }
    fn from_hand_now(&self, a: Action) -> bool { matches!(a, Action::Cast(..) | Action::At(..) | Action::HandAbility(..) | Action::HandAbilityX(..)) }
    /// A card whose effect comes at the end step: the pilot has its own window for it.
    fn later_card(&self, q: u8, a: Action) -> bool { a.cast().is_some_and(|(f, _)| self.from_card(q, f).is_some_and(|c| self.def(c).r.before_end)) }

    // ---- the end of a turn
    /// At the end of an opponent's turn: what is in hand, and before the person's own turn also what their permanents can do.
    /// (A sacrifice alone doesn't raise the question, nor a card that only protects.)
    pub fn human_end(&mut self, p: u8) {
        let last = self.opps(self.active).first() == Some(&p);
        let title = format!("The end of {}turn", self.whose(self.active));
        for _ in 0..20 {
            let a = self.human_act(p, When::End, &title, None, |g| {
                let mut v = g.actions(p, true);
                v.retain(|&a| !g.only_gives(a, !0));
                let opens = |a: &Action| match *a {
                    Action::Cast(f, _) => g.from_card(p, f).is_some_and(|c| g.def(c).r.protect.0 == 0),
                    Action::Ability(id, k, _) => last && g.idx(id).and_then(|i| g.act_at(i, k)).is_some_and(|a| a.sac_f.is_none() && !a.fights()),
                    _ => true,
                };
                if v.iter().any(opens) { v } else { vec![] }
            }, |g, acts| {
                let mut r = g.ranked(p, g.brief(p, acts).into_iter().filter(|&a| !g.later_card(p, a) && g.patience(p, a).is_none()).collect());
                if !last { g.save_for_end_step(p, &mut r, 0.05); g.hold_back(p, &mut r) }
                r.first().filter(|r| r.0 > 0.05).map_or(Action::Pass, |r| r.1)
            });
            let Some(a) = a else { return };
            say!(self, " {} at the end of the turn:", self.name(p));
            let before = self.stamp(p);
            self.act(p, a);
            if self.stamp(p) == before { return }
        }
    }
    /// Just before the end step of the turn before the person's: instants whose effect comes there.
    pub(super) fn human_before_end(&mut self, p: u8) {
        let title = format!("Before the end step of {}turn", self.whose(self.active));
        let acts = |g: &Game| g.actions(p, true).into_iter().filter(|&a| g.later_card(p, a)).collect::<Vec<_>>();
        let hint = |g: &Game, acts: &[Action]| {
            let mut g = g.probe();
            (g.depth, g.ending) = (0, true);
            let ok: Vec<Action> = g.actions(p, true).into_iter().filter(|a| acts.contains(a)).collect();
            g.ranked(p, ok).first().filter(|r| r.0 > 0.05).map_or(Action::Pass, |r| r.1)
        };
        while let Some(a) = self.human_act(p, When::End, &title, None, acts, hint) {
            say!(self, " {} before the end step:", self.name(p));
            self.act(p, a);
        }
    }
}
