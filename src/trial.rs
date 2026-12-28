//! One card from a fixed position, many times, with every choice of its owner made at random (`podsim trial FILE`): what can come of it.
//! tools/forge_check/ plays the same scenes in Forge and compares the two sets of results; the position is tools/forge_check/position.txt.
//! FILE: {"props": deck, "cards": {name: deck}}, each deck as the page makes them ("with": the entry and what it needs). Jobs come in on stdin,
//! a line each: card TAB scene TAB attached (0/1) TAB most samples; an answer is a line of JSON, with the results as Check.java writes them.
use crate::db::*;
use crate::game::*;
use crate::human::*;
use std::collections::{BTreeMap, HashMap};

const KW: [(u64, &str); 13] = [(FLYING, "fly"), (REACH, "reach"), (HASTE, "haste"), (VIGILANCE, "vig"), (TRAMPLE, "tramp"), (DEATHTOUCH, "death"), (LIFELINK, "life"), (FIRST, "first"), (DOUBLE, "double"), (MENACE, "menace"), (HEXPROOF, "hex"), (INDESTRUCTIBLE, "ind"), (SHROUD, "shroud")];
/// The greatest X that is tried.
const MOST_X: i32 = 3;
static SET: Settings = Settings { focus: 1.5, max_turns: 200 };

struct Table<'a> { g: Game, had: Vec<Vec<CardId>>, place: &'a [Vec<String>], front: &'a HashMap<CardId, CardId> }

impl Table<'_> {
    fn card(&self, n: &str) -> Result<CardId, String> { self.g.db.index.get(n).copied().ok_or(format!("no card {n}")) }
    fn permanent(&mut self, p: u8, c: CardId) -> u32 {
        let id = self.g.enter(c, p, p, 0, false, false, None);
        // (a 0/0 doesn't stay)
        self.g.drop_triggers();
        self.g.settle();
        self.g.drop_triggers();
        self.g.refresh();
        if let Some(i) = self.g.idx(id) { let m = &mut self.g.bf[i]; (m.sick, m.tapped, m.born) = (false, false, 0) }
        id
    }
    fn set_up(&mut self) -> Result<(), String> {
        for q in &mut self.g.pl { (q.cmd_zone, q.partner_zone) = (false, false); q.hand.clear(); q.library.clear(); q.gy.clear() }
        (self.g.turn, self.g.pl[0].land_drops, self.g.phase) = (5, 1, Phase::Main1);
        for l in self.place {
            let p: usize = l[0].parse().map_err(|_| "seat")?;
            let flag = l.get(3).map_or("", |s| s);
            let n = l[2].strip_prefix("token:").map_or(&l[2][..], |t| t.split(':').nth(1).unwrap_or(""));
            if l[1] == "life" { self.g.pl[p].life = n.parse().map_err(|_| "life")?; self.g.pl[p].woke_at = self.g.pl[p].life; continue }
            let c = self.card(n)?;
            if !self.g.def(c).token { self.had[p].push(c) }
            match &l[1][..] {
                "hand" => self.g.pl[p].hand.push(c),
                "graveyard" => self.g.pl[p].gy.push(c),
                // (the top card first)
                "library" => self.g.pl[p].library.insert(0, c),
                _ => { let id = self.permanent(p as u8, c); let i = self.g.idx(id).unwrap(); if flag == "tapped" { self.g.bf[i].tapped = true } if flag == "+1" { self.g.bf[i].counters = 1 } }
            }
        }
        for q in &mut self.g.pl { (q.landed, q.entered, q.newcomers, q.drawn, q.cast_all, q.cast_non, q.spells) = (0, 0, 0, 0, 0, 0, 0) }
        self.g.refresh();
        Ok(())
    }
    fn mana(&mut self, p: usize) { self.g.pl[p].pool = [10; 6] }
    fn find(&self, p: u8, n: &str) -> usize { let c = self.g.db.index[n]; self.g.bf.iter().position(|m| m.ctrl == p && m.card == c).expect("a permanent of the position") }
    fn one(&mut self, l: Vec<Action>) -> bool {
        if l.is_empty() { return false }
        let k = self.g.rng.below(l.len());
        self.g.act(self.g.active, l[k]);
        self.g.settle();
        true
    }
    fn cast(&mut self, p: u8, n: &str) -> Result<bool, String> {
        let c = self.card(n)?;
        self.had[p as usize].push(c);
        self.g.pl[p as usize].hand.push(c);
        let k = self.g.pl[p as usize].hand.len() - 1;
        let a = if self.g.def(c).types & LAND != 0 { Action::Land(From::Hand(k)) } else { Action::Cast(From::Hand(k), 1) };
        Ok(self.g.legal(p, a) && self.one(vec![a]))
    }
    /// What happened, or None if there was nothing to do.
    fn scene(&mut self, name: &str, scene: &str, worn: bool) -> Result<Option<String>, String> {
        self.set_up()?;
        if scene == "cast" || scene == "hand" {
            let c = self.card(name)?;
            let q = &mut self.g.pl[0];
            q.hand.push(c);
            let k = q.hand.len() - 1;
            self.had[0].push(c);
            self.mana(0);
            let d = self.g.def(c);
            let few = d.cost.x > 0 || d.r.life_x;
            let mut l: Vec<Action> = self.g.actions_of(0, false, true).into_iter().filter(|a| match *a {
                Action::Cast(From::Hand(j), x) | Action::At(From::Hand(j), x, _) => j == k && scene == "cast" && (!few || x <= MOST_X || x == crate::game::SNEAK || (crate::game::OMEN + 1..=crate::game::OMEN + MOST_X).contains(&x)),
                Action::Protect(j, _) => j == k && scene == "cast",
                Action::HandAbilityX(j, _, x) => j == k && scene == "hand" && x <= MOST_X,
                Action::Cycle(j) | Action::HandAbility(j, _) => j == k && scene == "hand",
                _ => false,
            }).collect();
            if scene == "cast" && d.types & LAND != 0 && self.g.legal(0, Action::Land(From::Hand(k))) { l.push(Action::Land(From::Hand(k))) }
            if !self.one(l) { return Ok(None) }
            return Ok(Some(self.both()));
        }
        let mut id = 0;
        if !name.is_empty() && scene != "saga" {
            let c = self.card(name)?;
            self.had[0].push(c);
            id = self.permanent(0, c);
            let Some(i) = self.g.idx(id) else { return Ok(None) };
            self.g.bf[i].born = self.g.turn;
            if worn {
                self.g.bf[i].attached = self.g.bf[self.find(0, "Grizzly Bears")].id;
                self.g.refresh();
                self.g.settle();
                if self.g.idx(id).is_none_or(|i| self.g.bf[i].attached == 0) { return Ok(None) }
            }
        }
        match scene {
            "use" => {
                self.mana(0);
                let l = self.g.actions_of(0, false, true).into_iter().chain(self.g.crews(0)).filter(|a| match *a {
                    Action::Ability(j, k, x) => j == id && (x > 0 && x <= MOST_X || k < LENT && self.g.def(self.g.bf[self.g.idx(id).unwrap()].card).r.act.get(k as usize).is_none_or(|a| a.cost.x == 0)),
                    Action::Equip(j, t) => j == id && t != 0,
                    Action::Crew(j) => j == id,
                    _ => false,
                }).collect();
                if !self.one(l) { return Ok(None) }
            }
            "die" => { let i = self.g.idx(id).unwrap(); self.g.leave(i, How::Sacrifice); self.g.settle() }
            "ally" => { self.mana(0); if !self.cast(0, "Hill Giant")? { return Ok(None) } }
            "sorcery" => { self.mana(0); if !self.cast(0, "Divination")? { return Ok(None) } }
            "gain" => { self.mana(0); if !self.cast(0, "Angel's Mercy")? { return Ok(None) } }
            "land" => if !self.cast(0, "Forest")? { return Ok(None) },
            "allydies" => { let i = self.find(0, "Bronze Sable"); self.g.leave(i, How::Destroy); self.g.settle() }
            "foedies" => { let i = self.find(1, "Hill Giant"); self.g.leave(i, How::Destroy); self.g.settle() }
            "attack" => {
                for m in &mut self.g.bf { if m.ctrl != 0 && m.types & CREATURE != 0 { m.tapped = true } }
                let mut l = vec![self.g.bf[self.find(0, "Grizzly Bears")].id, self.g.bf[self.find(0, "Wind Drake")].id];
                l.push(id);
                if let Some(Auto::Picks(_, go)) = self.g.human.as_mut().and_then(|h| h.auto.as_mut()).map(|a| &mut a.0) { *go = l.into_iter().map(|i| (i, 1)).collect() }
                self.g.phase = Phase::Combat;
                self.g.combats(None);
                self.g.settle();
            }
            "foe" => { (self.g.active, self.g.turn) = (1, 6); self.g.pl[1].land_drops = 1; self.mana(1); if !self.cast(1, "Craw Wurm")? { return Ok(None) } }
            "upkeep" | "theirs" => {
                self.g.active = if scene == "upkeep" { 0 } else { 1 };
                self.g.begin_turn();
                return Ok(Some(self.dump()));
            }
            // a Saga from its first chapter to the third
            "saga" => {
                self.mana(0);
                if !self.cast(0, name)? { return Ok(None) }
                let mut all = self.dump();
                for _ in 0..2 { if self.g.over { break } self.g.active = 0; for q in &mut self.g.pl { q.pool = [0; 6] } self.g.begin_turn(); all = all + "\n" + &self.dump() }
                return Ok(Some(all));
            }
            "sit" => {}
            s => return Err(format!("scene {s}")),
        }
        Ok(Some(self.both()))
    }
    /// Now, and after the end of the turn.
    fn both(&mut self) -> String {
        let now = self.dump();
        if self.g.over { return now + "\nover" }
        self.g.phase = Phase::Main2;
        self.g.end_turn();
        now + "\n" + &self.dump()
    }
    fn named(&self, c: CardId) -> String {
        let d = self.g.def(c);
        if !d.token { return d.name.clone() }
        // ("Soldier 1/1 white" is a Soldier, "Lander colorless" a Lander)
        let w: Vec<&str> = d.name.split(' ').collect();
        let n = w.iter().position(|x| x.split_once('/').is_some_and(|(a, b)| a.parse::<i32>().is_ok() && b.parse::<i32>().is_ok())).unwrap_or(w.len());
        if w[0] == "Morphed" { return "face-down".into() }
        let n = w[..n].iter().position(|x| x.contains('_') || ["colorless", "white", "blue", "black", "red", "green"].contains(x)).unwrap_or(n);
        w[..n].join(" ")
    }
    fn perm_name(&self, m: &Perm) -> String {
        if m.noted.is_some() { return "face-down".into() }
        let n = self.named(m.card);
        if n == "face-down" { return n }
        n + if self.is_token(m) { "~" } else { "" }
    }
    fn is_token(&self, m: &Perm) -> bool { let c = m.orig.unwrap_or(m.card); m.copy || m.myriad || self.g.def(c).token && !self.front.contains_key(&c) }
    fn dump(&self) -> String {
        let g = &self.g;
        let list = |l: &[CardId]| { let mut v: Vec<&str> = l.iter().map(|&c| g.def(c).name.as_str()).collect(); v.sort(); v.join(",") };
        (0..g.pl.len()).map(|p| {
            let q = &g.pl[p];
            if !q.alive { return "lost".into() }
            // exile: what is nowhere else
            let mut gone = self.had[p].clone();
            let real = |m: &Perm| { let c = m.noted.unwrap_or(m.orig.unwrap_or(m.card)); self.front.get(&c).copied().unwrap_or(c) };
            let mut odd = vec![];
            for c in q.hand.iter().chain(&q.library).chain(&q.gy).copied().chain(g.bf.iter().filter(|m| m.owner == p as u8 && !self.is_token(m)).map(real)) {
                match gone.iter().position(|x| *x == c) { Some(k) => { gone.swap_remove(k); } None => odd.push(c) }
            }
            let mut table: Vec<String> = g.bf.iter().filter(|m| m.ctrl == p as u8).map(|m| self.perm(m)).collect();
            table.sort();
            format!("life {} | poison {} | energy {} | mana {} | hand {} | grave {} | exile {}{} | library {} | table {}", q.life, q.poison, q.energy, q.pool.iter().sum::<i32>(), list(&q.hand), list(&q.gy), list(&gone),
                if odd.is_empty() { String::new() } else { format!(" (from nowhere: {})", list(&odd)) }, q.library.len(), table.join("; "))
        }).collect::<Vec<_>>().join(" || ")
    }
    fn perm(&self, m: &Perm) -> String {
        let mut s = self.perm_name(m);
        if m.types & CREATURE != 0 {
            s += &format!(" {}/{}", m.p, m.t);
            for (k, n) in KW { if m.kw & k != 0 { s += " "; s += n } }
            if m.dmg > 0 { s += &format!(" dmg{}", m.dmg) }
        }
        if m.tapped { s += " T" }
        if m.counters != 0 { s += &format!(" +{}", m.counters) }
        let other = m.charge + m.stun + m.shields + m.cells + m.age + m.finality as i32;
        if other != 0 { s += &format!(" #{other}") }
        if m.attached != 0 { s += &self.g.idx(m.attached).map_or(" on player".into(), |i| format!(" on {}/{}", self.perm_name(&self.g.bf[i]), self.g.bf[i].ctrl)) }
        if m.owner != m.ctrl { s += &format!(" of {}", m.owner) }
        s
    }
}

pub fn run(file: &str, position: &str) -> Result<(), String> {
    use std::io::{BufRead, Write};
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("{p}: {e}"));
    let v: serde_json::Value = serde_json::from_str(&read(file)?).map_err(|e| e.to_string())?;
    let maps = maps_of(".")?;
    let decks: Vec<(String, String)> = std::iter::once(("(props)".to_string(), v["props"].to_string())).chain(v["cards"].as_object().ok_or("cards")?.iter().map(|(k, d)| (k.clone(), d.to_string()))).collect();
    let db: &'static Db = Box::leak(Box::new(Db::build(&read("data/oracle.json")?, &maps, &decks)?));
    let place: Vec<Vec<String>> = read(position)?.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).map(|l| l.split('|').map(String::from).collect()).collect();
    let mut front = HashMap::new();
    for (i, c) in db.cards.iter().enumerate() { for b in [c.back, c.half, c.night].into_iter().flatten() { front.entry(b).or_insert(i as CardId); } }
    let out = std::io::stdout();
    std::panic::set_hook(Box::new(|_| {}));
    for l in std::io::stdin().lock().lines() {
        let l = l.map_err(|e| e.to_string())?;
        let j: Vec<&str> = l.split('\t').collect();
        let [name, scene, worn, most] = j[..] else { return Err(format!("a job has four fields: {l}")) };
        let most: usize = most.parse().map_err(|_| "samples")?;
        let deck = db.decks.iter().position(|d| d.slug == name).unwrap_or(0);
        let note = db.index.get(name).map(|&c| &db.cards[c as usize].r).filter(|r| r.blank).map(|r| r.note.clone());
        let (mut seen, mut bad): (BTreeMap<String, usize>, BTreeMap<String, usize>) = Default::default();
        if let Some(n) = note { bad.insert(format!("blank: {n}"), 1); }
        let (mut n, mut quiet, mut none, start) = (0, 0, 0, std::time::Instant::now());
        let long = || start.elapsed().as_secs() >= 45;
        while bad.is_empty() && n < most && !long() && quiet < if seen.len() < 2 { 30 } else { 60 + 12 * seen.len() } {
            let mut g = Game::new(db, &SET, &[deck, 0, 0], 1000 + n as u64);
            let mut h = Human::new(0, vec![]);
            h.auto = Some((Auto::Picks(Rng(0x9E37_79B9 ^ (n as u64 + 1).wrapping_mul(0x2545F4914F6CDD1D)), vec![]), vec![]));
            g.human = Some(Box::new(h));
            n += 1;
            quiet += 1;
            let mut t = Table { g, had: vec![vec![]; 3], place: &place, front: &front };
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| t.scene(name, scene, worn == "1"))) {
                Ok(Ok(Some(s))) => { let k = seen.entry(s).or_insert(0); if *k == 0 { quiet = 0 } *k += 1 }
                Ok(Ok(None)) => none += 1,
                Ok(Err(e)) => { bad.insert(e, 1); }
                Err(e) => { bad.insert(format!("crash: {}", e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()), 1); }
            }
        }
        writeln!(out.lock(), "{}", serde_json::json!({ "card": name, "scene": scene, "n": n, "none": none, "full": n < most && !long(), "bad": bad, "out": seen })).map_err(|e| e.to_string())?;
    }
    Ok(())
}
