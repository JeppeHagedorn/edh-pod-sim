//! podsim: four Commander decks, one table.
//! DECK: a slug of data/decks, or a deck file from anywhere ("x/mydeck.json", tools/deck.mjs).
//!   podsim run DECK,DECK,DECK,DECK [-n GAMES] [--seed S] [--mc SEATS] [--rollouts R] [--rounds K] [--focus F] [--greedy SEATS] [--oldmull SEATS]
//!       [--swap SEAT --cut 'CARD|CARD' --add 'CARD|CARD' --k N]   turns N random cards of the first kind into the second
//!       [--idle SEATS]   these have only lands and no commander: how fast the others are with nobody in the way
//!       [--threads T]   (default: every core)
//!   podsim watch DECK,DECK,DECK,DECK [--seed S] [...]     one game, play by play
//!   podsim hands DECK,DECK,DECK,DECK [-n GAMES]           opening hands kept whatever they are, and who won (for tools/mulligans.py)
//!   podsim cards DECK[,DECK...]                          mapping report
//!   podsim differ DECK[,DECK,DECK,DECK] [-n GAMES] [--seed S] [--kinds K+K] [--rollouts R] [--rounds K] [--check R] [--check-rounds K] [--without DECK,DECK] [--out FILE] [--same]
//!       the default pilot's games, and what Monte Carlo would do otherwise in the first deck's seat (one deck: random others)
//!   podsim split DECK[,DECK,DECK,DECK] --ways main,commander+hold@24/1,full [...]
//!       the same games with Monte Carlo deciding only those kinds of things (src/lab.rs, src/second.rs; tools/second.py adds up what both write)
//!   podsim trial FILE --position FILE                     single cards from a fixed position, for tools/forge_check (src/trial.rs)
#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;
mod lab;
use podsim::db::*;
use podsim::game::*;
use podsim::pilot::Mc;
use std::sync::atomic::{AtomicU64, Ordering};

fn main() {
    if let Err(e) = real_main() {
        eprintln!("podsim: {e}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    if std::env::args().nth(1).as_deref() == Some("json") {
        // one request per line, as the web page sends them (for tests)
        for l in std::io::stdin().lines() { println!("{}", podsim::web::handle(&l.map_err(|e| e.to_string())?)) }
        return Ok(());
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(cmd), Some(list)) = (args.first(), args.get(1)) else {
        return Err("usage: podsim run|watch|cards DECK,DECK,DECK,DECK [options] (see src/main.rs)".into());
    };
    let opt = |k: &str, d: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1).cloned()).unwrap_or(d.to_string());
    let num = |k: &str, d: &str| opt(k, d).parse::<f64>().map_err(|_| format!("{k}: number expected"));
    if cmd == "differ" || cmd == "split" { return lab::run(cmd, list, &opt, &|k| args.iter().any(|a| a == k)) }
    // --- names4
    if cmd == "alone" { let f = opt("--names", ""); return podsim::alone::run((!f.is_empty()).then_some(&f[..]), opt("--converted", "0").parse().map_err(|_| "--converted")?, opt("--seed", "1").parse().map_err(|_| "--seed")?, opt("--seeds", "4").parse().map_err(|_| "--seeds")?) }
    if cmd == "trial" { return podsim::trial::run(list, &opt("--position", "tools/forge_check/position.txt")) }
    // (a deck may be a file of its own from anywhere, "x/mydeck.json", as tools/deck.mjs writes it)
    let names: Vec<String> = list.split(',').map(String::from).collect();
    let mut slugs = names.clone();
    slugs.sort();
    slugs.dedup();
    let root = opt("--root", ".");
    // (what a deck from elsewhere is called in the tables)
    let titles: Vec<&str> = names.iter().map(|n| n.rsplit('/').next().unwrap().trim_end_matches(".json")).collect();
    let db: &'static Db = Box::leak(Box::new(Db::load(&root, &slugs)?));
    if cmd == "cards" { return report(db) }
    if cmd == "kinds" {
        // each card of the deck as the mulligan rule sees it: land, cheap spell, cheap mana source, other
        let g = Game::new(db, &Settings { focus: 1.5, max_turns: 200 }, &[0, 0], 1);
        let s: String = db.decks[0].cards.iter().map(|&c| match g.hand_kind(&[c]) { (1, ..) => 'l', (_, 1, _) => 'c', (_, _, 1) => 'r', _ => '-' }).collect();
        println!("{s:?}");
        return Ok(());
    }
    if !db.unmapped.is_empty() { return Err(format!("cards without a mapping:\n  {}", db.unmapped.join("\n  "))) }
    if !(2..=4).contains(&names.len()) { return Err("2 to 4 decks".into()) }
    let decks: Vec<usize> = names.iter().map(|n| slugs.iter().position(|s| s == n).unwrap()).collect();
    let set: &'static Settings = Box::leak(Box::new(Settings { focus: num("--focus", "1.5")? as f32, max_turns: 200 }));
    let mask = |k: &str| -> Result<u8, String> {
        Ok(opt(k, "").split(',').filter(|s| !s.is_empty())
            .map(|s| s.parse::<u8>().ok().filter(|n| (1..=4).contains(n)).ok_or(format!("{k}: seats 1-4, e.g. 1,3")))
            .collect::<Result<Vec<u8>, _>>()?.iter().fold(0, |a, s| a | 1 << (s - 1)))
    };
    let (seats, greedy, old, idle) = (mask("--mc")?, mask("--greedy")?, mask("--oldmull")?, mask("--idle")?);
    let hands = cmd == "hands";
    let mc = (seats != 0).then_some(Mc { seats, rollouts: num("--rollouts", "48")? as u32, top: 4, rounds: num("--rounds", "2")? as u32 });
    let swap = match opt("--swap", "").as_str() {
        "" => None,
        s => {
            let list = |k: &str| opt(k, "").split('|').map(|n| db.index.get(n).copied().ok_or(format!("{k}: no card {n:?} in these decks"))).collect::<Result<Vec<_>, String>>();
            let seat: usize = s.parse().map_err(|_| "--swap: a seat, 1-4")?;
            Some((seat - 1, list("--cut")?, list("--add")?, num("--k", "1")? as usize))
        }
    };
    let seed = num("--seed", "1")? as u64;
    // seats[k]: which entry of the list sits k-th; everyone gets every seat equally often
    let start = |seed: u64, log: bool| {
        let n = decks.len();
        let rot: Vec<usize> = (0..n).map(|k| (k + seed as usize) % n).collect();
        let order: Vec<usize> = rot.iter().map(|&k| decks[k]).collect();
        let mut g = Game::new(db, set, &order, seed);
        if log { g.log = Some(vec![]) }
        if let Some((e, cut, add, k)) = &swap { g.swap_cards(rot.iter().position(|r| r == e).unwrap(), cut, add, *k, seed) }
        g.mc = mc.map(|m| Mc { seats: (0..n).fold(0, |a, s| a | ((m.seats >> rot[s] & 1) << s)), ..m });
        for s in 0..n {
            g.pl[s].greedy = greedy >> rot[s] & 1 == 1;
            if hands || old >> rot[s] & 1 == 1 { g.pl[s].mull = Mull::Count }
        }
        for s in (0..n).filter(|&s| idle >> rot[s] & 1 == 1) {
            let q = &mut g.pl[s];
            let land = q.library.iter().chain(&q.hand).copied().find(|&c| db.cards[c as usize].types & LAND != 0).expect("a land");
            for c in q.library.iter_mut().chain(&mut q.hand) { *c = land }
            (q.cmd_zone, q.partner_zone, q.mull) = (false, false, Mull::Force(7));
        }
        // half of the players keep a random hand, the others play by the simple rule
        let mut r = Rng(seed ^ 0x51ED_2701);
        if hands {
            for q in &mut g.pl {
                let x = r.below(40);
                if x < 20 { q.mull = Mull::Force(if x < 11 { 7 } else if x < 17 { 6 } else { 5 }) }
            }
        }
        g.mulligans();
        let kept: Vec<_> = if hands { (0..n).filter(|&s| matches!(g.pl[s].mull, Mull::Force(_))).map(|s| (s, g.pl[s].hand.len(), g.hand_kind(&g.pl[s].hand))).collect() } else { vec![] };
        g.play();
        for (s, size, (l, c, r)) in kept { println!("{},{s},{size},{l},{c},{r},{}", names[rot[s]], (g.over && g.pl[s].alive) as u8) }
        (g, rot)
    };
    if cmd == "watch" {
        let (g, _) = start(seed, true);
        for l in g.log.as_ref().unwrap() { println!("{l}") }
        match (0..g.pl.len()).find(|&p| g.over && g.pl[p].alive) {
            Some(p) => println!("winner: {} on turn {}", g.name(p as u8), g.turn),
            None => println!("no winner after {} turns", g.turn),
        }
        return Ok(());
    }
    let n = num("-n", "1000")? as u64;
    let next = AtomicU64::new(0);
    let t0 = std::time::Instant::now();
    let threads = num("--threads", "0")? as usize;
    let threads = if threads > 0 { threads } else { std::thread::available_parallelism().map_or(4, |x| x.get()) };
    let k = decks.len();
    // --slow MS: names the games that took longer
    let slow = num("--slow", "-1")?;
    let mut res: Vec<(u64, Option<usize>, usize, u32, Stats, Vec<usize>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads).map(|_| std::thread::Builder::new().stack_size(podsim::STACK).spawn_scoped(s, || {
            let mut out = vec![];
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n { return out }
                let t = std::time::Instant::now();
                let (g, rot) = start(seed + i, false);
                if slow >= 0.0 && t.elapsed().as_millis() as f64 > slow as f64 { eprintln!("slow {} {} {} ms turn {}", args[1], seed + i, t.elapsed().as_millis(), g.turn) }
                let w = (0..k).find(|&p| g.over && g.pl[p].alive);
                let mut stats = g.stats.clone();
                stats.marks = g.marks;
                stats.outs = std::array::from_fn(|s| { let (p, t) = stats.outs[s]; (rot.get(p as usize).map_or(255, |&e| e as u8), t) });
                out.push((seed + i, w.map(|p| rot[p]), w.unwrap_or(9), g.turn, stats, rot));
            }
        }).unwrap()).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    if hands { return Ok(()) }
    res.sort_by_key(|r| r.0);
    let secs = t0.elapsed().as_secs_f64();
    if let Some(path) = args.iter().position(|a| a == "--csv").and_then(|i| args.get(i + 1)) {
        // own: how many turns the winner had; outs: who:by whom:in which turn of theirs (0: by nobody else, in their own turn)
        let mut s = String::from("seed,winner,turns,own,outs\n");
        for r in &res {
            let own = if r.2 < k { r.4.turns[r.2] } else { 0 };
            let outs: Vec<String> = (0..k).filter(|&s| r.4.outs[s].1 > 0).map(|s| { let (by, t) = r.4.outs[s]; format!("{}:{}:{t}", r.5[s] + 1, if by == 255 { 0 } else { by + 1 }) }).collect();
            s += &format!("{},{},{},{own},{}\n", r.0, r.1.map_or("".into(), |w| (w + 1).to_string()), r.3, outs.join(";"))
        }
        std::fs::write(path, s).map_err(|e| e.to_string())?;
    }
    println!("{n} games in {secs:.1} s ({:.1} games/s)", n as f64 / secs);
    println!("{:<4}{:<14}{:>8}{:>8}{:>10}{:>10}{:>10}{:>12}", "", "deck", "win %", "+-", "mana/rnd", "drawn", "damage", "cmdr round");
    for e in 0..k {
        let w = res.iter().filter(|r| r.1 == Some(e)).count() as f64 / n as f64;
        let (mut mana, mut drawn, mut dmg, mut cast, mut casts) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for r in &res {
            let s = r.5.iter().position(|&x| x == e).unwrap();
            mana += r.4.mana_spent[s] as f64 / (r.3 as f64 / k as f64);
            drawn += r.4.cards_drawn[s] as f64;
            dmg += r.4.dmg_dealt[s] as f64;
            if r.4.cmd_cast[s] > 0 {
                cast += (r.4.cmd_cast[s] as f64 / k as f64).ceil();
                casts += 1.0;
            }
        }
        let m = n as f64;
        println!("{:<4}{:<14}{:>8.1}{:>8.1}{:>10.2}{:>10.1}{:>10.1}{:>12.2}", e + 1, titles[e], 100.0 * w, 196.0 * (w * (1.0 - w) / m).sqrt(), mana / m, drawn / m, dmg / m, cast / f64::max(casts, 1.0));
    }
    // the second commander, and what a deck counts (`Game::marks`): in how many games, when first, and who wins
    for e in 0..k {
        let mut first: std::collections::BTreeMap<&str, Vec<(u32, bool)>> = Default::default();
        for r in &res {
            let s = r.5.iter().position(|&x| x == e).unwrap();
            let mut seen: Vec<&str> = vec![];
            let partner = (r.4.partner_cast[s] > 0).then_some((s as u8, "second commander", r.4.partner_cast[s]));
            for &(p, what, turn) in partner.iter().chain(&r.4.marks) {
                if p as usize != s || seen.contains(&what) { continue }
                seen.push(what);
                first.entry(what).or_default().push((turn.div_ceil(k as u32), r.1 == Some(e)));
            }
        }
        let all = res.iter().filter(|r| r.1 == Some(e)).count();
        for (what, mut l) in first {
            l.sort();
            let won = l.iter().filter(|x| x.1).count();
            println!("{} {what}: in {:.1}% of games, first in round {} (median; 10-90% {}-{}), wins {:.1}% with it, {:.1}% without", titles[e], 100.0 * l.len() as f64 / n as f64, l[l.len() / 2].0, l[l.len() / 10].0, l[l.len() * 9 / 10].0,
                100.0 * won as f64 / l.len() as f64, 100.0 * (all - won) as f64 / (n as f64 - l.len() as f64).max(1.0));
        }
    }
    // Shigeki's loop: how often, when, and what came of it
    for e in 0..k {
        let l: Vec<(u32, u8, bool)> = res.iter().filter_map(|r| { let s = r.5.iter().position(|&x| x == e).unwrap(); let (t, how) = r.4.looped[s]; (how > 0).then_some((t.div_ceil(k as u32), how, r.1 == Some(e))) }).collect();
        if l.is_empty() { continue }
        let mut t: Vec<u32> = l.iter().map(|x| x.0).collect();
        t.sort();
        let (share, won) = (l.len() as f64 / n as f64, l.iter().filter(|x| x.2).count() as f64);
        let rest = res.iter().filter(|r| r.1 == Some(e)).count() as f64 - won;
        println!("{} loop: in {:.1}% of games, median round {} (10-90% {}-{}), mean {:.2}; drawn out {}, milled {}, only mana {}; wins {:.1}% with it, {:.1}% without", titles[e], 100.0 * share, t[t.len() / 2], t[t.len() / 10], t[t.len() * 9 / 10],
            t.iter().sum::<u32>() as f64 / t.len() as f64, l.iter().filter(|x| x.1 == 3).count(), l.iter().filter(|x| x.1 == 2).count(), l.iter().filter(|x| x.1 == 1).count(), 100.0 * won / l.len() as f64, 100.0 * rest / (n as f64 - l.len() as f64).max(1.0));
    }
    let seat: Vec<String> = (0..k).map(|s| format!("{:.1}", 100.0 * res.iter().filter(|r| r.2 == s).count() as f64 / n as f64)).collect();
    let mut t: Vec<u32> = res.iter().filter(|r| r.1.is_some()).map(|r| r.3.div_ceil(k as u32)).collect();
    t.sort();
    let q = |f: f64| t.get((t.len() as f64 * f) as usize).copied().unwrap_or(0);
    println!("win % by seat: {} | last round: median {}, 10-90% {}-{} | unfinished: {}", seat.join(" / "), q(0.5), q(0.1), q(0.9), res.iter().filter(|r| r.1.is_none()).count());
    Ok(())
}

fn report(db: &Db) -> Result<(), String> {
    for d in &db.decks {
        let mut ids: Vec<CardId> = d.cards.iter().copied().chain([d.commander]).chain(d.partner).collect();
        ids.sort();
        ids.dedup();
        let un: Vec<&str> = db.unmapped.iter().filter_map(|u| u.strip_prefix(&format!("{}: ", d.slug))).collect();
        let cards: Vec<&Card> = ids.iter().map(|&i| &db.cards[i as usize]).collect();
        let approx: Vec<_> = cards.iter().filter(|c| !c.r.note.is_empty() && !c.r.blank).collect();
        let blank: Vec<_> = cards.iter().filter(|c| c.r.blank).collect();
        println!("{}: {} cards | {} exact ({} with a fixed play), {} approximated, {} do nothing, {} not mapped", d.slug, cards.len(), cards.len() - approx.len() - blank.len() - un.len(), cards.iter().filter(|c| c.r.note.is_empty() && !c.r.play.is_empty()).count(), approx.len(), blank.len(), un.len());
        for c in approx { println!("  ~ {}: {}", c.name, c.r.note) }
        for c in cards.iter().filter(|c| !c.r.play.is_empty()) { println!("  . {}: {}", c.name, c.r.play) }
        for c in blank { println!("  - {}: {}", c.name, c.r.note) }
        for c in un { println!("  ? {c}") }
    }
    Ok(())
}
