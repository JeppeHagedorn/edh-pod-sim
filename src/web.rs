//! Requests of the web page (site/app.js), JSON in and out:
//!   {"init": {"oracle": text, "maps": [[name, text]], "decks": [[slug, text]]}}   first; again when there are other decks (a deck from elsewhere
//!            has its cards in "with": {"oracle": {}, "tokens": {}, "cards": {}}, made by web/deck.js; what can't be read there does nothing)
//!   {"check": {"maps": [[name, text]], "with": text}}                             which of those cards and tokens the engine can't read, and why
//!   {"sim": {"decks": [slug...], "seed": s, "n": games, "mc": M}}                 [seed, winner, rounds] per game
//!   {"game": {"decks": [...], "seed": s, "seat": deck index or null, "moves": [...], "from": line,
//!            "mc": M, "tape": [...], "think": decisions}}
//! A game with a seat stops at each of its questions ("ask": act, pick, attack, block; `Ask` in human.rs) and goes on with one move
//! more: {"act": k}, {"pick": [k...]} (or {"same": [k...]}: the answer to all such questions this turn), {"attack": [[creature, player]...]}, {"block": [[blocker, attacker]...]}: always {ask: hint}; or
//! {"pass": "turn" | "mine" | "all"} in answer to act and attack: nothing more this turn, or until the person's next turn, but for what
//! aims at the person ("all": not even that; "turn" or "mine" in answer to such a question: no more of those this turn either).
//! {"hold": true | false} answers nothing: the same question comes again, and from there on the person is asked (or not) after each spell of their own.
//! An attack goes for a player, or for a planeswalker: 256 + its id.
//! The answer to a game: the log and the table after each line (from line `from` on), "first": the table at line `from` as it is now (an
//! answer may change it without a line), "ask", and "fights": [attacker, [blockers]] at that moment.
//! The engine keeps the game as it was before each turn and goes on from the last one that the moves still agree with; "fresh": it doesn't.
//! M: {"decks": [bool per deck], "rollouts": r} or null: who plays with Monte Carlo. A game stops with "think" when it has
//! made that many new decisions; the answer's tape goes into the next request.
//! Decks take their seats as on the command line (rotated by the seed), so a seed is the same game everywhere.
use crate::db::*;
use crate::game::*;
use crate::human::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

/// The cards and decks, and what they were made from (as a hash).
static DB: Mutex<Option<(u64, &'static Db)>> = Mutex::new(None);
fn db() -> Result<&'static Db, String> { DB.lock().unwrap().map(|d| d.1).ok_or("not initialised".into()) }
static SET: Settings = Settings { focus: 1.5, max_turns: 200 };

#[derive(Deserialize)]
struct McReq { decks: Vec<bool>, rollouts: u32 }
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Req {
    Init { oracle: String, maps: Vec<(String, String)>, decks: Vec<(String, String)> },
    Check { maps: Vec<(String, String)>, with: String },
    Sim { decks: Vec<String>, seed: u64, n: u64, #[serde(default)] mc: Option<McReq> },
    Game { decks: Vec<String>, seed: u64, seat: Option<usize>, #[serde(default)] moves: Vec<Move>, #[serde(default)] from: usize,
           #[serde(default)] mc: Option<McReq>, #[serde(default)] tape: Vec<(usize, u8)>, #[serde(default)] think: u32, #[serde(default)] fresh: bool },
}

/// The game last asked for, before each of its turns.
struct Saved {
    key: String,
    moves: Vec<Move>,
    tape: Vec<(usize, u8)>,
    log: Vec<String>,
    snaps: Vec<Snap>,
    turns: Vec<Turn>,
}
/// How many moves, choices of Monte Carlo and lines of the log there were by then.
struct Turn { moves: usize, tape: usize, lines: usize, game: Game }
thread_local! { static SAVED: RefCell<Option<Saved>> = const { RefCell::new(None) } }

pub fn handle(s: &str) -> String {
    serde_json::from_str::<Req>(s).map_err(|e| e.to_string()).and_then(answer).unwrap_or_else(|e| json!({ "error": e })).to_string()
}
fn table(slugs: &[String], seed: u64) -> Result<(Game, Vec<usize>), String> {
    let db = db()?;
    let decks = slugs.iter().map(|s| db.decks.iter().position(|d| d.slug == *s).ok_or(format!("no deck {s}"))).collect::<Result<Vec<_>, _>>()?;
    let n = decks.len();
    if !(2..=4).contains(&n) { return Err("2 to 4 decks".into()) }
    let rot: Vec<usize> = (0..n).map(|k| ((k as u64 + seed) % n as u64) as usize).collect();
    let order: Vec<usize> = rot.iter().map(|&k| decks[k]).collect();
    Ok((Game::new(db, &SET, &order, seed), rot))
}
fn pilot(m: &Option<McReq>, rot: &[usize]) -> Option<crate::pilot::Mc> {
    let m = m.as_ref()?;
    let seats = rot.iter().enumerate().fold(0, |a, (s, &k)| a | (m.decks.get(k) == Some(&true)) as u8 * (1 << s));
    (seats != 0).then_some(crate::pilot::Mc { seats, rollouts: m.rollouts.clamp(1, 400), top: 4, rounds: 2 })
}
fn answer(r: Req) -> Result<Value, String> {
    match r {
        Req::Init { oracle, maps, decks } => {
            let mut h = std::hash::DefaultHasher::new();
            (&oracle, &maps, &decks).hash(&mut h);
            let key = h.finish();
            if DB.lock().unwrap().is_none_or(|d| d.0 != key) {
                let db = Db::build(&oracle, &maps, &decks)?;
                if !db.unmapped.is_empty() { return Err(format!("cards without a mapping: {}", db.unmapped.join(", "))) }
                // (games hold on to the old one: it stays in memory. The page starts a new instance instead)
                *DB.lock().unwrap() = Some((key, Box::leak(Box::new(db))));
                SAVED.take();
            }
            let db = db()?;
            let kind = |c: &Card| if c.types & LAND != 0 { "land" } else if c.types & CREATURE != 0 { "creature" } else if c.types & ARTIFACT != 0 { "artifact" }
                else if c.types & ENCHANTMENT != 0 { "enchantment" } else if crate::game::is_battle(c.types) { "battle" } else if c.types & PLANESWALKER != 0 { "planeswalker" } else if c.types & INSTANT != 0 { "instant" } else { "sorcery" };
            Ok(json!({ "subtypes": db.sub_types.len(), "cards": db.cards.iter().map(|c| json!([c.name, kind(c), c.mv, (c.token || c.face) as u8, c.r.note, c.r.play, c.engine, c.r.blank as u8, c.r.missing])).collect::<Vec<_>>() }))
        }
        Req::Check { maps, with } => Ok(json!({ "refused": Db::check(&maps, &with)? })),
        Req::Sim { decks, seed, n, mc } => {
            let mut out = vec![];
            for s in seed..seed + n {
                let (mut g, rot) = table(&decks, s)?;
                g.mc = pilot(&mc, &rot);
                g.mulligans();
                g.play();
                let w = (0..rot.len()).find(|&p| g.over && g.pl[p].alive);
                out.push((s, w.map_or(-1, |p| rot[p] as i32), g.turn.div_ceil(rot.len() as u32), w.map_or(-1, |p| p as i32)));
            }
            Ok(json!({ "games": out }))
        }
        Req::Game { decks, seed, seat, moves, from, mc, tape, think, fresh } => {
            let key = format!("{decks:?} {seed} {seat:?} {:?}", mc.as_ref().map(|m| (&m.decks, m.rollouts)));
            let old = SAVED.take().filter(|s| !fresh && s.key == key);
            let (mut g, rot) = table(&decks, seed)?;
            (g.log, g.snaps) = (Some(vec![]), Some(vec![]));
            g.mc = pilot(&mc, &rot);
            if g.mc.is_some() {
                g.tape = Some(Box::new(Tape { done: tape.clone(), at: 0, left: think.max(1) }));
                g.human = Some(Box::new(Human::new(255, vec![])));
            }
            if let Some(s) = seat {
                let p = rot.iter().position(|&k| k == s).ok_or("no such seat")?;
                g.human = Some(Box::new(Human::new(p as u8, moves.clone())));
            }
            let (mut turns, mut dealt): (Vec<Turn>, bool) = (vec![], false);
            if let Some(mut s) = old {
                let same = |t: &Turn| s.moves.get(..t.moves).is_some_and(|a| moves.get(..t.moves) == Some(a)) && s.tape.get(..t.tape).is_some_and(|a| tape.get(..t.tape) == Some(a));
                s.turns.truncate(s.turns.iter().rposition(same).map_or(0, |k| k + 1));
                turns = s.turns;
                if let Some(t) = turns.pop() {
                    dealt = true;
                    let was = std::mem::replace(&mut g, t.game);
                    s.log.truncate(t.lines);
                    s.snaps.truncate(t.lines);
                    (g.log, g.snaps) = (Some(s.log), Some(s.snaps));
                    if let (Some(h), Some(w)) = (&mut g.human, was.human) { h.moves = w.moves }
                    if let (Some(h), Some(w)) = (&mut g.tape, was.tape) { (h.done, h.left) = (w.done, w.left) }
                }
            }
            let keep = seat.is_some() || g.mc.is_some();
            if !dealt { g.mulligans() }
            g.play_from(|g| if keep {
                let (log, snaps) = (g.log.take(), g.snaps.take());
                turns.push(Turn { moves: g.human.as_ref().map_or(0, |h| h.next), tape: g.tape.as_ref().map_or(0, |t| t.at), lines: log.as_ref().map_or(0, |l| l.len()), game: g.clone() });
                (g.log, g.snaps) = (log, snaps);
            });
            let ask = g.human.as_mut().and_then(|h| h.ask.take());
            let fights = g.human.as_mut().map(|h| std::mem::take(&mut h.fights));
            let win = if ask.is_some() { None } else { (0..rot.len()).find(|&p| g.over && g.pl[p].alive) };
            let (log, snaps) = if ask.is_some() { let h = g.human.take().unwrap(); (h.log, h.snaps) } else {
                let last = g.snap();
                let mut s = g.snaps.take().unwrap();
                s.push(last);
                (g.log.take().unwrap(), s)
            };
            // the table after a line is how it was at the next one
            let from = from.min(log.len());
            let out = json!({ "seats": rot, "names": (0..rot.len()).map(|p| g.name(p as u8)).collect::<Vec<_>>(), "human": seat.and_then(|s| rot.iter().position(|&k| k == s)),
                       "from": from, "log": &log[from..], "snaps": &snaps[from + 1..], "first": snaps[from], "ask": ask, "fights": fights, "tape": g.tape.as_ref().map(|t| &t.done), "winner": win, "turn": g.turn });
            if keep { SAVED.set(Some(Saved { key, moves, tape: g.tape.take().map_or(vec![], |t| t.done), log, snaps, turns })) }
            Ok(out)
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use std::cell::RefCell;
    thread_local! { static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) } }

    #[no_mangle]
    pub extern "C" fn alloc(len: usize) -> *mut u8 {
        Box::into_raw(vec![0u8; len].into_boxed_slice()) as *mut u8
    }
    /// # Safety
    /// `ptr` comes from `alloc(len)`, filled with UTF-8; it is freed here.
    #[no_mangle]
    pub unsafe extern "C" fn run(ptr: *mut u8, len: usize) -> usize {
        let s = String::from_utf8(Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len)).into_vec()).unwrap_or_default();
        let out = super::handle(&s).into_bytes();
        let n = out.len();
        OUT.with(|o| *o.borrow_mut() = out);
        n
    }
    #[no_mangle]
    pub extern "C" fn out_ptr() -> *const u8 {
        OUT.with(|o| o.borrow().as_ptr())
    }
}
