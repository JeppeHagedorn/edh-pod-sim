//! What Monte Carlo would do otherwise than the default pilot, and what it wins by that (`podsim differ` and `podsim split`; notes in CLAUDE.md).
//! Both write one JSON object per line; `tools/second.py` adds them up.
use podsim::db::*;
use podsim::game::*;
use podsim::pilot::Mc;
use podsim::second::{bit, take_notes, Second, KINDS, MAIN};
use serde_json::{json, Value};
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

/// The decks that are shown.
fn shown(root: &str) -> Result<Vec<String>, String> {
    let mut v = vec![];
    for f in std::fs::read_dir(format!("{root}/data/decks")).map_err(|e| format!("data/decks: {e}"))? {
        let p = f.map_err(|e| e.to_string())?.path();
        let (Some(slug), true) = (p.file_stem().and_then(|s| s.to_str()), p.extension().is_some_and(|e| e == "json")) else { continue };
        let d: Value = serde_json::from_str(&std::fs::read_to_string(&p).map_err(|e| e.to_string())?).map_err(|e| format!("{slug}: {e}"))?;
        if d["hidden"] != true { v.push(slug.to_string()) }
    }
    v.sort();
    Ok(v)
}

/// "commander+hold", "main" (what `--mc` decides), "every".
fn kinds(s: &str) -> Result<u16, String> {
    s.split('+').try_fold(0, |a, k| Ok(a | match k {
        "main" => MAIN,
        "every" => (1 << KINDS.len()) - 1,
        k => bit(KINDS.iter().find(|x| x.1 == k).ok_or_else(|| format!("no kind {k:?}: main, every, {}", KINDS.map(|x| x.1).join(", ")))?.0),
    }))
}

#[derive(Clone)]
enum Way { Second(Second), Full(Mc) }

pub fn run(cmd: &str, list: &str, opt: &dyn Fn(&str, &str) -> String, has: &dyn Fn(&str) -> bool) -> Result<(), String> {
    let num = |k: &str, d: &str| opt(k, d).parse::<u64>().map_err(|_| format!("{k}: whole number expected"));
    let root = opt("--root", ".");
    let given: Vec<String> = list.split(',').map(String::from).collect();
    if given.len() != 1 && given.len() != 4 { return Err("one deck (three others are drawn for each seed) or four, the watched one first".into()) }
    // one deck: the others are drawn from those that are shown
    let without = opt("--without", "");
    let others: Vec<String> = if given.len() == 4 { vec![] } else { shown(&root)?.into_iter().filter(|d| *d != given[0] && !without.split(',').any(|w| w == d)).collect() };
    if given.len() == 1 && others.len() < 3 { return Err("too few other decks".into()) }
    let mut slugs: Vec<String> = given.iter().chain(&others).cloned().collect();
    slugs.sort();
    slugs.dedup();
    let db: &'static Db = Box::leak(Box::new(Db::load(&root, &slugs)?));
    if !db.unmapped.is_empty() { return Err(format!("cards without a mapping:\n  {}", db.unmapped.join("\n  "))) }
    let set: &'static Settings = Box::leak(Box::new(Settings { focus: 1.5, max_turns: 200 }));
    let base = Second { seat: 0, kinds: kinds(&opt("--kinds", "every"))?, follow: cmd == "split", top: num("--top", "4")? as usize, rollouts: num("--rollouts", if cmd == "split" { "12" } else { "24" })? as u32,
        rounds: num("--rounds", "1")? as u32, check: num("--check", if cmd == "split" { "0" } else { "48" })? as u32, check_rounds: num("--check-rounds", "2")? as u32 };
    // NAME = kinds[@rollouts[/rounds[/check[/rounds]]]], or full[@..]: a seat as `--mc` makes it
    let ways: Vec<(String, Way)> = if cmd == "differ" { vec![] } else {
        opt("--ways", "main").split(',').map(|w| {
            let (k, n) = w.split_once('@').unwrap_or((w, ""));
            let n: Vec<u32> = n.split('/').filter(|x| !x.is_empty()).map(|x| x.parse().map_err(|_| format!("{w}: whole numbers after the @"))).collect::<Result<_, _>>()?;
            let at = |i: usize, d: u32| n.get(i).copied().unwrap_or(d);
            let (rollouts, rounds) = (at(0, base.rollouts), at(1, base.rounds));
            Ok((w.to_string(), if k == "full" { Way::Full(Mc { seats: 0, rollouts, top: base.top, rounds }) }
                else { Way::Second(Second { kinds: kinds(k)?, rollouts, rounds, check: at(2, base.check), check_rounds: at(3, base.check_rounds), ..base }) }))
        }).collect::<Result<_, String>>()?
    };
    let (n, seed, same) = (num("-n", "20")?, num("--seed", "1")?, has("--same"));
    let threads = match num("--threads", "0")? { 0 => std::thread::available_parallelism().map_or(4, |x| x.get()), t => t as usize };
    let out: Mutex<Box<dyn Write + Send>> = Mutex::new(match opt("--out", "").as_str() {
        "" => Box::new(std::io::stdout()),
        f => Box::new(std::fs::OpenOptions::new().create(true).append(true).open(f).map_err(|e| format!("{f}: {e}"))?),
    });
    let next = AtomicU64::new(0);
    std::thread::scope(|s| {
        for _ in 0..threads {
            std::thread::Builder::new().stack_size(podsim::STACK).spawn_scoped(s, || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n { return }
                let seed = seed + i;
                let mut pod = given.clone();
                if pod.len() == 1 {
                    let mut o = others.clone();
                    Rng(seed ^ 0x3C6E_F372_FE94_F82B).shuffle(&mut o);
                    pod.extend(o.into_iter().take(3));
                }
                // (the seats as in `podsim run`, so that `podsim watch POD --seed SEED` shows this game)
                let rot: Vec<usize> = (0..4).map(|k| (k + seed as usize) % 4).collect();
                let order: Vec<usize> = rot.iter().map(|&k| slugs.iter().position(|x| *x == pod[k]).unwrap()).collect();
                let seat = rot.iter().position(|&k| k == 0).unwrap();
                let play = |second: Option<Second>, mc: Option<Mc>, log: bool| {
                    let t = std::time::Instant::now();
                    let mut g = Game::new(db, set, &order, seed);
                    if log { g.log = Some(vec![]) }
                    (g.second, g.mc) = (second.map(|s| Second { seat: seat as u8, ..s }), mc.map(|m| Mc { seats: 1 << seat, ..m }));
                    g.mulligans();
                    g.play();
                    (g.over && g.pl[seat].alive, t.elapsed().as_millis() as u64, g)
                };
                let name = pod.join(",");
                let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut lines: Vec<Value> = vec![];
                if cmd == "differ" {
                    take_notes();
                    let (won, ms, g) = play(Some(base), None, same);
                    let notes = take_notes();
                    if same {
                        let (_, _, plain) = play(None, None, true);
                        if plain.log != g.log { eprintln!("seed {seed} of {name}: NOT the default pilot's game") }
                    }
                    for d in notes.diffs {
                        lines.push(json!({"seed": seed, "pod": name, "turn": d.turn, "round": d.turn.div_ceil(4), "own": d.active as usize == seat, "kind": KINDS[d.kind as usize].1, "ours": d.ours, "other": d.other, "cards": d.cards,
                            "score": d.score, "first": d.first, "gain": d.gain, "se": d.se}));
                    }
                    let asked: serde_json::Map<String, Value> = KINDS.iter().zip(notes.asked).filter(|x| x.1 > 0).map(|(k, n)| (k.1.to_string(), n.into())).collect();
                    lines.push(json!({"seed": seed, "pod": name, "won": won, "turns": g.turn, "asked": asked, "crowded": notes.crowded, "ms": ms}));
                } else {
                    let (won, ms, g) = play(None, None, false);
                    let mut w = serde_json::Map::new();
                    for (name, way) in &ways {
                        take_notes();
                        let (won, ms, g) = match way { Way::Second(s) => play(Some(*s), None, false), Way::Full(m) => play(None, Some(*m), false) };
                        let k = take_notes();
                        w.insert(name.clone(), json!({"won": won, "ms": ms, "turns": g.turn, "followed": k.diffs.iter().filter(|d| d.followed).count()}));
                    }
                    lines.push(json!({"seed": seed, "pod": name, "won": won, "ms": ms, "turns": g.turn, "ways": w}));
                }
                lines
                }));
                // (Monte Carlo gets into positions that nobody has seen: one crash doesn't end the run)
                let Ok(lines) = done else { eprintln!("seed {seed} of {name}: crashed"); continue };
                let mut o = out.lock().unwrap();
                for l in lines { let _ = writeln!(o, "{l}"); }
                let _ = o.flush();
            }).unwrap();
        }
    });
    Ok(())
}
