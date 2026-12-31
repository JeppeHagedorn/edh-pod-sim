//! Does every card switch on itself what it needs (`Any`)? Each is played in the scenes of src/trial.rs, all choices at random, once with nothing switched on but what it asks for itself, and
//! once with everything that any card asks for: the same seed has to end the same way. Where it doesn't, the flag that makes the difference is looked for: either the card should ask for it
//! (`Any::of` and what that calls in src/db.rs), or the rule behind the flag does something by itself. `podsim alone [--names FILE] [--converted N --seed S] [--seeds N]`, and a test.
use crate::db::*;
use crate::trial;
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const SCENES: [&str; 23] = ["cast", "hand", "use", "twice", "late", "die", "attack", "upkeep", "theirs", "ally", "sorcery", "gain", "land", "allydies", "allysac", "foedies", "foe", "saga", "leaves", "wait", "after", "grave", "ally:Llanowar Elves"];
/// Besides the position of the comparison with Forge one with more kinds of permanents, for cards that ask for them.
const MORE: [&str; 12] = ["0|battlefield|Jace Beleren", "0|battlefield|Isamaru, Hound of Konda", "0|battlefield|Rancor|on", "0|battlefield|Bonesplitter|on", "0|battlefield|token:t:Treasure", "0|battlefield|token:c:Clue",
    "0|battlefield|Raging Goblin", "1|battlefield|Jace Beleren", "1|battlefield|Glorious Anthem", "0|graveyard|Llanowar Elves", "0|hand|Raging Goblin", "0|hand|Shock"];
const EXTRA: [&str; 3] = ["Craw Wurm", "Angel's Mercy", "Llanowar Elves"];

/// (card, scene, what is missing or "?", alone, with everything)
pub struct Gap { pub card: String, pub scene: String, pub flags: Vec<&'static str>, pub alone: String, pub all: String }

struct Library { cards: Value, tokens: Value, hand: BTreeSet<String>, ours: HashSet<String> }
impl Library {
    fn read(maps: &[(String, String)]) -> Result<Library, String> {
        let mut v: Value = serde_json::from_str(&std::fs::read_to_string("data/library/works.json").map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let (mut hand, mut ours) = (BTreeSet::new(), HashSet::new());
        for (_, t) in maps {
            let m: Value = serde_json::from_str(t).map_err(|e| e.to_string())?;
            hand.extend(m["cards"].as_object().into_iter().flatten().map(|x| x.0.clone()));
            ours.extend(m["tokens"].as_object().into_iter().flatten().map(|x| x.0.clone()));
        }
        Ok(Library { cards: v["cards"].take(), tokens: v["tokens"].take(), hand, ours })
    }
    /// The tokens of the library that an entry names.
    fn tokens_in(&self, e: &Value, out: &mut Map<String, Value>) {
        match e {
            Value::String(s) => if !self.ours.contains(s) && !out.contains_key(s) { if let Some(t) = self.tokens.get(s) { out.insert(s.clone(), t.clone()); self.tokens_in(t, out) } },
            Value::Array(v) => v.iter().for_each(|x| self.tokens_in(x, out)),
            Value::Object(m) => m.values().for_each(|x| self.tokens_in(x, out)),
            _ => {}
        }
    }
    /// A deck file of these cards, with what isn't made by hand brought along.
    fn deck(&self, names: &[String]) -> String {
        let (mut oracle, mut tokens, mut cards, mut all) = (Map::new(), Map::new(), Map::new(), Map::new());
        for n in names {
            all.insert(n.clone(), 1.into());
            let Some(c) = self.cards.get(n).filter(|_| !self.hand.contains(n)) else { continue };
            let mut f = json!({ "cost": c[0], "type": c[1], "text": c[3] });
            if let Some((p, t)) = c[2].as_str().and_then(|s| s.split_once('/')) { f["power"] = p.into(); f["toughness"] = t.into() }
            oracle.insert(n.clone(), f);
            let e = if c[6].is_object() { c[6].clone() } else { json!({}) };
            self.tokens_in(&e, &mut tokens);
            cards.insert(n.clone(), e);
        }
        json!({ "name": "alone", "commander": "Isamaru, Hound of Konda", "identity": "WUBRG", "tribe": "Goblin", "cards": all, "with": { "oracle": oracle, "tokens": tokens, "cards": cards } }).to_string()
    }
}

/// All cards made by hand (or `only`), and these converted ones.
pub fn gaps(only: Option<&[String]>, converted: &[String], seeds: u64) -> Result<(usize, Vec<Gap>), String> {
    let maps = maps_of(".")?;
    let lib = Library::read(&maps)?;
    let facts: Value = serde_json::from_str(&std::fs::read_to_string("data/oracle.json").map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let facts = &facts;
    let names: Vec<String> = match only { Some(o) => o.to_vec(), None => lib.hand.iter().filter(|n| facts.get(n.as_str()).is_some()).cloned().chain(converted.iter().cloned()).collect() };
    let mut places = trial::places("tools/forge_check/position.txt")?;
    let mut rich = places[""].clone();
    rich.extend(MORE.iter().map(|l| l.split('|').map(String::from).collect::<Vec<_>>()));
    places.insert("rich".into(), rich);
    let props: Vec<String> = places.values().flatten().filter(|l| l[1] != "life" && !l[2].starts_with("token:")).map(|l| l[2].clone()).chain(EXTRA.iter().map(|s| s.to_string())).collect::<BTreeSet<_>>().into_iter().collect();
    let text = std::fs::read_to_string("data/oracle.json").map_err(|e| e.to_string())?;
    // (not all at once: there are bits for 128 creature types)
    let chunks: Vec<Vec<String>> = names.chunks(60).map(|c| c.to_vec()).collect();
    let build = |c: &Vec<String>| -> Result<&'static Db, String> {
        // (a deck for each card: a few rules go by what is in the player's own)
        let deck = |n: &String| { let mut l: Vec<String> = props.iter().chain([n]).cloned().collect(); l.sort(); l.dedup(); lib.deck(&l) };
        Ok(Box::leak(Box::new(Db::build(&text, &maps, &[("(props)".to_string(), lib.deck(&props))].into_iter().chain(c.iter().map(|n| (n.clone(), deck(n)))).collect::<Vec<_>>())?)))
    };
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = |f: &(dyn Fn(usize) -> Result<(), String> + Sync)| -> Result<(), String> {
        next.store(0, std::sync::atomic::Ordering::SeqCst);
        std::thread::scope(|s| {
            let l: Vec<_> = (0..std::thread::available_parallelism().map_or(2, |n| n.get())).map(|_| std::thread::Builder::new().stack_size(crate::STACK).spawn_scoped(s, || {
                loop { let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst); if k >= chunks.len() { return Ok(()) } f(k)? }
            }).unwrap()).collect();
            l.into_iter().try_for_each(|h| h.join().map_err(|_| "a thread died".to_string())?)
        })
    };
    let dbs: Vec<std::sync::OnceLock<&'static Db>> = chunks.iter().map(|_| Default::default()).collect();
    let all = std::sync::Mutex::new(Any::default());
    let brought = |n: &str| !lib.ours.contains(n);
    let own = |db: &Db, n: &str| { let mut a = db.floor; for c in props.iter().map(String::as_str).chain([n]) { a |= db.alone(db.index[c], &brought) } a };
    work(&|k| {
        let db = *dbs[k].get_or_init(|| build(&chunks[k]).unwrap_or_else(|e| panic!("{e}")));
        let mut a = Any::default();
        for n in &chunks[k] { a |= db.alone(db.index[n.as_str()], &brought) }
        *all.lock().unwrap() |= a;
        Ok(())
    })?;
    let all = *all.lock().unwrap();
    let found = std::sync::Mutex::new(vec![]);
    work(&|k| {
        let db = *dbs[k].get().unwrap();
        for n in &chunks[k] {
            let mine = own(db, n);
            let c = &db.cards[db.index[n.as_str()] as usize];
            let worn = c.r.equip.is_some();
            let mut seen: BTreeMap<Vec<&'static str>, usize> = BTreeMap::new();
            for scene in SCENES {
                if (scene == "saga") != !c.r.chapters.is_empty() && scene == "saga" || (scene == "die") && c.types & CREATURE == 0 { continue }
                'at: for at in ["", "rich"] { for seed in 0..seeds {
                    let go = |any: Any| trial::once(db, any, n, scene, worn && !matches!(scene, "cast" | "hand" | "leaves" | "after" | "grave"), seed, &places[at]);
                    let (a, b) = (go(mine), go(all));
                    if a == b { continue }
                    // which of them is it?
                    let mut flags: Vec<&'static str> = all.each().filter(|(_, f)| mine | *f != mine && go(mine | *f) != a).map(|x| x.0).collect();
                    if flags.is_empty() { flags.push("?") }
                    let k = seen.entry(flags.clone()).or_insert(0);
                    *k += 1;
                    if *k == 1 { found.lock().unwrap().push(Gap { card: n.clone(), scene: format!("{scene}{}{at} #{seed}", if at.is_empty() { "" } else { "@" }), flags, alone: a, all: b }) }
                    break 'at;
                } }
            }
        }
        Ok(())
    })?;
    let mut v = found.into_inner().unwrap();
    v.sort_by(|a, b| (&a.flags, &a.card, &a.scene).cmp(&(&b.flags, &b.card, &b.scene)));
    Ok((names.len(), v))
}

/// N converted cards drawn at random.
pub fn some(n: usize, seed: u64) -> Result<Vec<String>, String> {
    let lib = Library::read(&maps_of(".")?)?;
    let mut l: Vec<(u64, &String)> = lib.cards.as_object().into_iter().flatten().filter(|(k, c)| c[6].is_object() && !lib.hand.contains(*k)).map(|(k, _)| {
        (k.bytes().fold(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3).rotate_left(23)), k)
    }).collect();
    l.sort();
    Ok(l.into_iter().take(n).map(|x| x.1.clone()).collect())
}

pub fn run(names: Option<&str>, converted: usize, seed: u64, seeds: u64) -> Result<(), String> {
    let only: Option<Vec<String>> = names.map(|f| std::fs::read_to_string(f).map(|s| s.lines().filter(|l| !l.is_empty()).map(String::from).collect())).transpose().map_err(|e| e.to_string())?;
    let (n, v) = gaps(only.as_deref(), &some(converted, seed)?, seeds)?;
    // (the first field of the two that isn't the same)
    let short = |a: &str, b: &str| a.split(['|', ';', '\n']).zip(b.split(['|', ';', '\n'])).find(|(x, y)| x != y).map_or((a.chars().take(150).collect(), b.chars().take(150).collect()), |(x, y)| (x.trim().to_string(), y.trim().to_string()));
    for g in &v { let (a, b) = short(&g.alone, &g.all); println!("{} | {} | {} | alone: {a} | all: {b}", g.flags.join("+"), g.card, g.scene) }
    let by: HashMap<String, usize> = v.iter().fold(HashMap::new(), |mut m, g| { *m.entry(g.flags.join("+")).or_insert(0) += 1; m });
    let mut by: Vec<_> = by.into_iter().collect();
    by.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{n} cards, {} differences: {by:?}", v.len());
    Ok(())
}
