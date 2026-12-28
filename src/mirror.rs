//! Mirrorform: every nonland permanent of a player becomes a copy of one permanent, for good. The rule, and when and at what the pilot
//! casts it. A child module of game.rs; what has to be looked for goes by `any.mirror`.
use super::*;
use crate::say;
use crate::human::Pick;

type Blocks = Vec<(u32, u8, Vec<u32>)>;

/// How many targets a pilot tries out.
const TRIED: usize = 5;
/// A gain smaller than this is no reason to give up the card and everything one's permanents could do: it ends the game or waits.
const LEAST: f32 = 60.0;
/// In the own turn at once, for this part of what it would gain just before the next one (everything untaps then and can attack).
const NOW: f32 = 0.7;
/// The same in answer to removal or a sweeper: so much better than casting it later with what is left.
const SAVES: f32 = 5.0;

impl Game {
    // ---- the rule
    /// It lies face down (Reality Shift, Cyber Conversion): whatever it copies, it is still a 2/2 without a name (708.10).
    fn face_down_now(&self, m: &Perm) -> bool {
        let d = self.def(self.looks(m));
        m.turned && d.token && d.types & CREATURE != 0 && m.orig.is_some_and(|o| self.def(o).night != Some(m.card))
    }
    /// Each nonland permanent of p's becomes a copy of this one (707.2: what is printed on it or what it copies itself; no counters, no
    /// changed types or size; {X} is 0). Nothing enters, nothing else about a permanent changes.
    pub(super) fn all_become(&mut self, p: u8, id: u32) {
        let Some(j) = self.idx(id) else { return };
        let src = &self.bf[j];
        let card = self.looks(src);
        let d = self.def(card);
        // the size of a token made in a size of its own, and of a card that was cast as a prototype
        let own = if let Some(s) = &src.skin { s.imprint } else { src.imprint };
        let pt = own.filter(|x| d.token || d.r.prototype == Some(x.0));
        let (also, common) = (src.also, src.common);
        let kind = |d: &Card| if d.r.loyalty > 0 { 1 } else if !d.r.chapters.is_empty() { 2 } else { 0 };
        let mut n = 0;
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            // (what an Aura made a land is one)
            if m.ctrl != p || m.types & LAND != 0 || m.id == id || self.face_down_now(m) { continue }
            n += 1;
            let (was, base) = (self.def(self.looks(m)), self.base_pt(i));
            // base power and toughness until end of turn come after what it copies
            let set = (m.tset != [0, 0]).then_some([base[0] + m.tset[0], base[1] + m.tset[1]]);
            let tbase = m.tbase;
            self.turn_into(i, card);
            let m = &mut self.bf[i];
            (m.turned, m.stays, m.robot, m.stage) = (false, true, false, false);
            match &mut m.skin { Some(s) => s.imprint = pt, None => m.imprint = pt }
            if let (Some(_), Some(x)) = (&m.skin, pt) { m.imprint = Some((x.0, 0)) }
            (m.also, m.common, m.x, m.used, m.tbase) = (also, common, 0, 0, tbase);
            m.owed.clear();
            // loyalty and lore are no charge counters
            if kind(was) != kind(d) { m.charge = 0 }
            // a creature isn't attached to anything, nor is what is neither Aura nor Equipment (704.5n, p)
            if d.types & CREATURE != 0 || d.r.equip.is_none() { m.attached = 0 }
            if let Some(x) = set { let b = self.base_pt(i); (self.bf[i].tset, self.bf[i].sized) = ([x[0] - b[0], x[1] - b[1]], None) }
        }
        self.refresh();
        for m in self.bf.iter_mut().filter(|m| m.ctrl == p && m.types & CREATURE == 0) { (m.attacking, m.blocking, m.blocked) = (None, false, false) }
        say!(self, "    {n} permanents of {} become copies of {}", self.name(p), d.name);
        if d.legendary && !common { self.one_legend(p, card) }
    }
    /// The legend rule for all of them at once: one stays.
    fn one_legend(&mut self, p: u8, card: CardId) {
        let all: Vec<usize> = (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl == p && m.card == card && !m.common && m.skin.is_none() && !m.myriad && !m.robot && !self.renamed(m) }).collect();
        if all.len() < 2 { return }
        // the pilot: one that can attack, with counters, a token before a card (a commander can be cast again)
        let best = |g: &Game| all.iter().copied().max_by_key(|&i| { let m = &g.bf[i]; (!m.sick && !m.tapped, !m.sick, m.counters, g.view(i).token, std::cmp::Reverse(m.id)) });
        // (a person sees what each of them really is)
        let of: Vec<Pick> = all.iter().map(|&i| { let m = &self.bf[i]; let k = Pick::Perm(m.id); match m.orig { Some(o) => Pick::With(Box::new(k), format!("really {}", self.def(o).name)), _ => k } }).collect();
        let kept = if self.is_human(p) { all[self.choose(p, "All of them are the same legend: which one stays?", Some(card), &of, |g| best(g).and_then(|i| all.iter().position(|&x| x == i)).unwrap_or(0))] } else { best(self).unwrap() };
        let ids: Vec<u32> = all.iter().filter(|&&i| i != kept).map(|&i| self.bf[i].id).collect();
        for id in ids { if let Some(i) = self.idx(id) { self.leave(i, How::Destroy) } }
        self.refresh();
    }

    // ---- the pilot
    pub(super) fn reflects(&self, c: CardId) -> bool {
        matches!(self.def(c).r.spell.first(), Some(Fx::Aim { fx, .. }) if matches!(fx[..], [Fx::AllBecome]))
    }
    /// Is this play the spell?
    pub(crate) fn mirrors(&self, p: u8, a: Action) -> bool {
        self.any.mirror && a.cast().and_then(|(f, _)| self.from_card(p, f)).is_some_and(|c| self.reflects(c))
    }
    /// It is in p's hand and can be cast now.
    pub(super) fn mirror_ready(&self, p: u8) -> Option<(Action, CardId)> {
        let h = &self.pl[p as usize].hand;
        let k = (0..h.len()).find(|&k| self.reflects(h[k]))?;
        let a = Action::Cast(From::Hand(k), 0);
        self.legal(p, a).then_some((a, h[k]))
    }
    /// The creatures worth becoming, on any battlefield, the best few first. A legend leaves one of all: only when it is far better.
    pub(crate) fn reflections(&self, p: u8) -> Vec<u32> {
        let mut all: Vec<(f32, u32, (CardId, Option<[i32; 2]>))> = (0..self.bf.len()).filter_map(|i| {
            let m = &self.bf[i];
            let c = self.looks(m);
            let d = self.def(c);
            if d.types & CREATURE == 0 || d.types & LAND != 0 || self.face_down_now(m) || !self.targetable_by(i, p, Some((2, INSTANT)), true) { return None }
            let pt = m.imprint.filter(|_| d.token).map(|x| x.0);
            let [a, b] = if d.r.pt.is_some() { self.base_pt(i) } else { pt.unwrap_or([d.p, d.t]) };
            let k = d.kw;
            let mut v = a as f32 * if k & CANT_ATTACK != 0 { 0.3 } else if k & (UNBLOCKABLE | SHADOW | ISLANDWALK) != 0 { 1.5 } else if k & FLYING != 0 { 1.3 } else if k & (MENACE | TRAMPLE | FEAR) != 0 { 1.1 } else { 0.8 };
            if k & DOUBLE != 0 { v *= 1.7 }
            v += 0.4 * b as f32 + d.engine;
            if d.legendary && !m.common { v *= 0.2 }
            Some((v, m.id, (c, pt)))
        }).collect();
        // (its own first: nobody can take that away in response)
        all.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| (self.bf[self.idx(a.1).unwrap()].ctrl != p).cmp(&(self.bf[self.idx(b.1).unwrap()].ctrl != p))).then(a.1.cmp(&b.1)));
        let mut seen = vec![];
        all.retain(|x| !seen.contains(&x.2) && { seen.push(x.2); true });
        all.truncate(TRIED);
        all.into_iter().map(|x| x.1).collect()
    }
    /// On a copy: the attack that comes next, if it is p's: the fight that is on, the combat of this turn, or that of the turn about to begin.
    pub(super) fn strike(&mut self, p: u8) {
        if self.over || !self.pl[p as usize].alive { return }
        if self.phase == Phase::Combat && self.bf.iter().any(|m| m.attacking.is_some()) {
            let b = if self.declaring { None } else { Some(self.fight_now()) };
            return self.fight_on(b.as_deref())
        }
        if self.active == p { if self.attack_ahead() { self.attack_now() } } else if self.last_before(p) { self.strike_next(p) }
    }
    fn fight_now(&self) -> Blocks {
        self.bf.iter().filter_map(|m| m.attacking.map(|q| (m.id, q, self.fights.iter().find(|f| f.0 == m.id).map_or(vec![], |f| f.1.clone())))).collect()
    }
    /// The end of the turn before p's.
    fn last_before(&self, p: u8) -> bool {
        self.active != p && self.aside && self.extra_turns.is_empty() && self.opps(self.active).first() == Some(&p)
    }
    /// On a copy: p's next turn, no more than its attack.
    fn strike_next(&mut self, p: u8) {
        if self.over || !self.pl[p as usize].alive { return }
        for m in &mut self.bf {
            (m.tp, m.tt, m.tset, m.tbase, m.tkw, m.crewed, m.dmg, m.attacking) = (0, 0, [0, 0], None, 0, false, 0, None);
            if m.ctrl == p { m.sick = false; if m.stun > 0 { m.stun -= 1 } else { m.tapped = false } }
        }
        (self.active, self.phase, self.aside, self.end_step, self.declaring) = (p, Phase::Main1, false, false, false);
        self.fights.clear();
        self.refresh();
        self.attack_now();
    }
    /// What the spell (g: after it) gains p, the next attack counted on both sides.
    pub(crate) fn mirror_gain(&self, p: u8, g: &Game, w: &[f32; 4]) -> f32 {
        let (mut with, mut without) = (g.probe(), self.probe());
        with.strike(p);
        without.strike(p);
        with.score(p, w) - without.score(p, w) - LEAST
    }
    /// The best score after p's permanents have become one of `of` and `then`.
    fn best_mirror(&self, p: u8, of: &[u32], w: &[f32; 4], then: &dyn Fn(&mut Game)) -> Option<(f32, u32)> {
        of.iter().map(|&id| {
            let mut g = self.probe();
            g.all_become(p, id);
            g.settle();
            then(&mut g);
            g.settle();
            (g.score(p, w), id)
        }).fold(None, |b: Option<(f32, u32)>, x| if b.is_none_or(|b| x.0 > b.0) { Some(x) } else { b })
    }
    /// What it would gain at the end of the turn before p's next one, if nothing changes.
    fn mirror_later(&self, p: u8, w: &[f32; 4]) -> f32 {
        let next = |g: &mut Game| g.strike_next(p);
        let Some((v, _)) = self.best_mirror(p, &self.reflections(p), w, &next) else { return f32::MIN };
        let mut g = self.probe();
        next(&mut g);
        v - g.score(p, w) - LEAST
    }
    /// What it would gain in this turn's combat once blockers are declared.
    fn mirror_in_combat(&self, p: u8, w: &[f32; 4]) -> f32 {
        let mut g = self.probe();
        g.phase = Phase::Combat;
        let att = g.choose_attacks();
        if att.is_empty() { return f32::MIN }
        for &(id, q) in &att { if let Some(i) = g.idx(id) { g.bf[i].attacking = Some(q); if g.bf[i].kw & VIGILANCE == 0 { g.bf[i].tapped = true } } }
        let mut b: Blocks = att.iter().map(|&(id, q)| (id, q, vec![])).collect();
        for q in g.opps(p) { g.choose_blocks(q, &mut b) }
        let Some((v, _)) = g.best_mirror(p, &g.reflections(p), w, &|g| g.combat_damage(&b)) else { return f32::MIN };
        g.combat_damage(&b);
        v - g.score(p, w) - LEAST
    }
    /// The spell waits for its moment: the end of the turn before p's, unless this one is as good or the last. Until then its mana is kept, if it
    /// is the best that p has. `floor`: what passing is worth.
    pub(super) fn hold_mirror(&self, p: u8, r: &mut Vec<(f32, Action)>, floor: f32) {
        let Some(&(v, a)) = r.iter().find(|x| self.mirrors(p, x.1)) else { return };
        let w = self.weights(p);
        let gain = v - floor;
        // to stay alive, or to win: at once
        if gain > 5e5 { return }
        let later = self.mirror_later(p, &w);
        // (the plays of a fight are compared without this)
        let gain = if self.phase == Phase::Combat { gain - LEAST } else { gain };
        let good = gain > 0.0 && gain >= NOW * later;
        let mut waits = false;
        let now = good && self.active == p && match self.phase {
            Phase::Main1 => { waits = self.mirror_in_combat(p, &w) > gain; !waits }
            Phase::Combat => !self.declaring,
            _ => false,
        };
        if now { return }
        let rest = r.iter().filter(|x| x.1 != a).map(|x| x.0 - floor).fold(0.0, f32::max);
        if waits || later > rest { r.retain(|x| x.1 == Action::Pass || { let mut g = self.probe(); g.act(p, x.1); g.over || g.legal(p, a) }) }
        r.retain(|x| x.1 != a);
        if r.is_empty() { r.push((floor, Action::Pass)) }
    }
    /// Something of q's is about to go (`kill`): is it better to cast it now (as a copy of what goes, or of what comes through) than to have
    /// what is left, and the spell with it? The target.
    pub(super) fn mirror_answer(&self, q: u8, kill: &dyn Fn(&mut Game)) -> Option<(Action, u32)> {
        if !self.any.mirror || self.active == q && self.phase != Phase::Combat && self.stack.is_empty() { return None }
        let (a, _) = self.mirror_ready(q)?;
        let w = self.weights(q);
        let next = |g: &mut Game| g.strike_next(q);
        let (v, id) = self.best_mirror(q, &self.reflections(q), &w, &|g| { kill(g); g.settle(); g.strike_next(q) })?;
        let mut g = self.probe();
        kill(&mut g);
        g.settle();
        let after = g.best_mirror(q, &g.reflections(q), &w, &next).map_or(f32::MIN, |x| x.0);
        next(&mut g);
        (v > g.score(q, &w).max(after) + SAVES).then_some((a, id))
    }
    /// The pilot's answer: cast, aimed at that one.
    pub(super) fn mirror_respond(&mut self, q: u8, kill: &dyn Fn(&mut Game)) -> bool {
        let Some((a, id)) = self.mirror_answer(q, kill) else { return false };
        say!(self, "  {} responds:", self.name(q));
        self.mirror_at(q, a, Some(id));
        true
    }
    pub(super) fn mirror_at(&mut self, q: u8, a: Action, id: Option<u32>) {
        // (what the removal is about waits meanwhile)
        let was = (self.doom.take(), std::mem::take(&mut self.sweep), std::mem::take(&mut self.sweeping), self.hurt, self.src_of, self.by_spell, self.by_colors, self.force.take());
        self.aim = id;
        self.act(q, a);
        self.aim = None;
        (self.doom, self.sweep, self.sweeping, self.hurt, self.src_of, self.by_spell, self.by_colors, self.force) = was;
    }
}
