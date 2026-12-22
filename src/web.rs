//! Requests of the web page (site/app.js), JSON in and out:
//!   {"init": {"oracle": text, "maps": [[name, text]], "decks": [[slug, text]]}}   once, first
//!   {"sim": {"decks": [slug...], "seed": s, "n": games}}                          [seed, winner, rounds] per game
//!   {"game": {"decks": [...], "seed": s, "seat": deck index or null, "moves": [...], "from": line}}
//! Decks take their seats as on the command line (rotated by the seed), so a seed is the same game everywhere.
use crate::db::*;
use crate::game::*;
use crate::human::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::OnceLock;

static DB: OnceLock<Db> = OnceLock::new();
static SET: Settings = Settings { focus: 1.5, max_turns: 200 };

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Req {
    Init { oracle: String, maps: Vec<(String, String)>, decks: Vec<(String, String)> },
    Sim { decks: Vec<String>, seed: u64, n: u64 },
    Game { decks: Vec<String>, seed: u64, seat: Option<usize>, #[serde(default)] moves: Vec<Move>, #[serde(default)] from: usize },
}

pub fn handle(s: &str) -> String {
    serde_json::from_str::<Req>(s).map_err(|e| e.to_string()).and_then(answer).unwrap_or_else(|e| json!({ "error": e })).to_string()
}
fn table(slugs: &[String], seed: u64) -> Result<(Game, Vec<usize>), String> {
    let db = DB.get().ok_or("not initialised")?;
    let decks = slugs.iter().map(|s| db.decks.iter().position(|d| d.slug == *s).ok_or(format!("no deck {s}"))).collect::<Result<Vec<_>, _>>()?;
    let n = decks.len();
    if !(2..=4).contains(&n) { return Err("2 to 4 decks".into()) }
    let rot: Vec<usize> = (0..n).map(|k| ((k as u64 + seed) % n as u64) as usize).collect();
    let order: Vec<usize> = rot.iter().map(|&k| decks[k]).collect();
    Ok((Game::new(db, &SET, &order, seed), rot))
}
fn answer(r: Req) -> Result<Value, String> {
    match r {
        Req::Init { oracle, maps, decks } => {
            if DB.get().is_none() {
                let db = Db::build(&oracle, &maps, &decks)?;
                if !db.unmapped.is_empty() { return Err(format!("cards without a mapping: {}", db.unmapped.join(", "))) }
                let _ = DB.set(db);
            }
            let db = DB.get().unwrap();
            let kind = |c: &Card| if c.types & LAND != 0 { "land" } else if c.types & CREATURE != 0 { "creature" } else if c.types & ARTIFACT != 0 { "artifact" }
                else if c.types & ENCHANTMENT != 0 { "enchantment" } else if c.types & INSTANT != 0 { "instant" } else { "sorcery" };
            Ok(json!({ "cards": db.cards.iter().map(|c| json!([c.name, kind(c), c.mv, c.token as u8, c.r.note, c.r.play])).collect::<Vec<_>>() }))
        }
        Req::Sim { decks, seed, n } => {
            let mut out = vec![];
            for s in seed..seed + n {
                let (mut g, rot) = table(&decks, s)?;
                g.mulligans();
                g.play();
                let w = (0..rot.len()).find(|&p| g.over && g.pl[p].alive);
                out.push((s, w.map_or(-1, |p| rot[p] as i32), g.turn.div_ceil(rot.len() as u32), w.map_or(-1, |p| p as i32)));
            }
            Ok(json!({ "games": out }))
        }
        Req::Game { decks, seed, seat, moves, from } => {
            let (mut g, rot) = table(&decks, seed)?;
            (g.log, g.snaps) = (Some(vec![]), Some(vec![]));
            if let Some(s) = seat {
                let p = rot.iter().position(|&k| k == s).ok_or("no such seat")?;
                g.human = Some(Box::new(Human { seat: p as u8, moves, next: 0, ask: None, log: vec![], snaps: vec![] }));
            }
            g.mulligans();
            g.play();
            let ask = g.human.as_mut().and_then(|h| h.ask.take());
            let win = if ask.is_some() { None } else { (0..rot.len()).find(|&p| g.over && g.pl[p].alive) };
            let (log, snaps) = if ask.is_some() { let h = g.human.take().unwrap(); (h.log, h.snaps) } else {
                let last = g.snap();
                let mut s = g.snaps.take().unwrap();
                s.push(last);
                (g.log.take().unwrap(), s)
            };
            // the table after a line is how it was at the next one
            let from = from.min(log.len());
            Ok(json!({ "seats": rot, "names": (0..rot.len()).map(|p| g.name(p as u8)).collect::<Vec<_>>(), "human": seat.and_then(|s| rot.iter().position(|&k| k == s)),
                       "from": from, "log": &log[from..], "snaps": &snaps[from + 1..], "first": if from == 0 { snaps.first() } else { None }, "ask": ask, "winner": win, "turn": g.turn }))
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
