//! A person's seat: questions, answers and replays.
use super::*;
use crate::human::*;

const DECKS: [&str; 27] = ["ghalta", "giada", "gisa", "lathliss", "sai", "zaffai", "borg", "satya", "gornog", "hermes", "wort", "sidisi", "brago", "hapatra", "alexios", "lightpaws", "shigeki", "loki", "magar", "irenicus", "alena", "xyris", "kastral", "vren", "sephiroth", "axonil", "ivy"];

pub(super) fn table(pod: &[&str], seed: u64, seat: u8, moves: Vec<Move>, auto: Option<Auto>) -> Game {
    let decks: Vec<usize> = pod.iter().map(|s| db().decks.iter().position(|d| d.slug == *s).unwrap()).collect();
    let mut g = Game::new(db(), set(), &decks, seed);
    (g.log, g.snaps) = (Some(vec![]), Some(vec![]));
    let mut h = Human::new(seat, moves);
    h.auto = auto.map(|a| (a, vec![]));
    g.human = Some(Box::new(h));
    g.mulligans();
    g.play();
    g
}
fn pod(seed: u64) -> ([&'static str; 4], u8) {
    let (mut pod, seat) = ([0, 1, 3, 6].map(|j| DECKS[(seed as usize + j) % DECKS.len()]), (seed % 4) as u8);
    if let Some(d) = std::env::var("DECK").ok().and_then(|d| DECKS.into_iter().find(|x| *x == d)) {
        if let Some(k) = pod.iter().position(|x| *x == d) { pod.swap(k, seat as usize) } else { pod[seat as usize] = d }
    }
    (pod, seat)
}
/// The answers are legal by their form, the hint included.
pub(super) fn sound(a: &Ask) {
    match a {
        // (a main phase with floating mana made by hand doesn't end unasked, even when nothing can be played)
        Ask::Act { choices, hint, when, .. } => assert!((choices.len() > 1 || matches!(when, When::Main1 | When::Main2)) && *hint < choices.len() && choices[0].kind == "pass" && choices[1..].iter().all(|c| c.kind != "pass" && c.card.is_some()), "{a:?}"),
        Ask::Pick { options, min, max, hint, title, .. } => {
            assert!(!title.is_empty() && min <= max && *max > 0 && *max <= options.len() && (options.len() > 1 || *min == 0), "{a:?}");
            assert!((*min..=*max).contains(&hint.len()) && hint.iter().enumerate().all(|(i, k)| *k < options.len() && !hint[..i].contains(k)), "{a:?}");
            assert!(options.iter().all(|o| o.card.is_some() || o.player.is_some() || o.text.is_some()), "{a:?}");
        }
        Ask::Attack { can, opps, walkers, only, must, most, alone, tax, hint } => {
            let ok = |&(id, t): &(u32, u32)| can.contains(&id) && (t < WALKER && opps.contains(&(t as u8)) || walkers.iter().any(|w| WALKER + w.0 == t)) && only.iter().all(|o| o.0 != id || o.1.contains(&t));
            assert!(hint.iter().all(ok) && hint.len() <= *most && must.iter().all(|id| can.contains(id) && hint.iter().any(|h| h.0 == *id)), "{a:?}");
            assert!((1..=can.len()).contains(most) && alone.iter().all(|id| can.contains(id) && (hint.len() == 1 || hint.iter().all(|h| h.0 != *id))), "{a:?}");
            assert!(only.iter().all(|o| can.contains(&o.0) && !o.1.is_empty()) && tax.iter().all(|t| opps.contains(&t.0) && t.1 > 0), "{a:?}");
        }
        Ask::Block { attackers, hint } => assert!(hint.iter().all(|h| attackers.iter().any(|a| a.0 == h.1 && a.1.contains(&h.0))), "{a:?}"),
        Ask::Think => panic!("nobody thinks here"),
    }
}
/// Plays to the end with these answers, then again from the moves: every prefix of them stops at the same question with the same
/// log, and all of them give the same game.
fn plays(seed: u64, auto: Auto, stops: usize) -> Game {
    let (pod, seat) = pod(seed);
    plays_in(pod, seat, seed, auto, stops)
}
pub(super) fn plays_in(pod: [&str; 4], seat: u8, seed: u64, auto: Auto, stops: usize) -> Game { plays_from(pod, seat, seed, auto, stops, first()) }
/// `HOLD=1`: the person is asked after each spell of their own.
fn first() -> Vec<Move> { if std::env::var("HOLD").is_ok() { vec![Move::Hold(true)] } else { vec![] } }
fn plays_from(pod: [&str; 4], seat: u8, seed: u64, auto: Auto, stops: usize, first: Vec<Move>) -> Game {
    let n = first.len();
    let mut g = table(&pod, seed, seat, first, Some(auto));
    let h = g.human.take().unwrap();
    let (asks, log) = (h.auto.unwrap().1, g.log.clone().unwrap());
    assert_eq!(asks.len() + n, h.moves.len(), "seed {seed}");
    asks.iter().for_each(sound);
    let step = (asks.len() / stops.max(1)).max(1);
    for k in (0..asks.len()).step_by(step) {
        let r = table(&pod, seed, seat, h.moves[..k + n].to_vec(), None).human.unwrap();
        assert_eq!(r.ask.as_ref(), Some(&asks[k]), "seed {seed}, question {k}");
        assert_eq!(r.log[..], log[..r.log.len()], "seed {seed}, question {k}");
        assert_eq!(r.snaps.len(), r.log.len() + 1);
    }
    let all = table(&pod, seed, seat, h.moves.clone(), None);
    assert!(all.human.unwrap().ask.is_none() && all.log.unwrap() == log, "seed {seed}: another game");
    g
}
#[test]
fn following_the_hints() {
    let mut won = 0;
    // (every pod of the list once)
    for seed in 0..DECKS.len() as u64 {
        let g = plays(seed, Auto::Hints, 6);
        won += g.pl[(seed % 4) as usize].alive as u32;
    }
    assert!((1..=15).contains(&won), "{won} of {} won", DECKS.len());
}
#[test]
fn any_legal_answer() {
    for seed in 100..134 { plays(seed, Auto::Random(Rng(seed)), 4); }
}
#[test]
fn holding_priority() {
    // one question more for a spell: the same games again from their moves, whatever is answered
    let mut own = 0;
    for seed in 0..6 {
        for auto in [Auto::Hints, Auto::Random(Rng(seed))] {
            let seat = (seed % 4) as u8;
            let mut pod = ["loki", "zaffai", "wort", "giada"];
            pod.swap(0, seat as usize);
            plays_from(pod, seat, seed, auto.clone(), 4, vec![Move::Hold(true)]);
            let g = table(&pod, seed, seat, vec![Move::Hold(true)], Some(auto));
            own += g.human.unwrap().auto.unwrap().1.iter().filter(|a| matches!(a, Ask::Act { title, .. } if title.ends_with(": respond first?"))).count();
        }
    }
    assert!(own > 20, "{own}");
}
#[test]
fn mulligan_by_hand() {
    let (pod, seat) = pod(5);
    let ask = |m: &[Move]| table(&pod, 5, seat, m.to_vec(), None);
    let no = Move::Pick(vec![1]);
    let g = ask(&[no.clone(), no.clone(), no.clone()]);
    assert!(matches!(g.human.as_ref().unwrap().ask, Some(Ask::Pick { min: 1, max: 1, ref options, .. }) if options.len() == 2));
    // the third one was the second that costs a card
    let g = ask(&[no.clone(), no.clone(), no, Move::Pick(vec![0])]);
    let h = g.human.as_ref().unwrap();
    assert!(matches!(h.ask, Some(Ask::Pick { min: 2, max: 2, ref options, .. }) if options.len() == 7 && options.iter().all(|o| o.hand)));
    let hand = h.snaps.last().unwrap().pl[seat as usize].hand.clone();
    let mut m = h.moves.clone();
    m.push(Move::Pick(vec![6, 0]));
    let g = ask(&m);
    let s = &g.human.as_ref().unwrap().snaps[0].pl[seat as usize];
    assert_eq!((&s.hand[..], s.lib), (&hand[1..6], 94));
}
/// Player 0 is a person who has made these moves.
pub(super) fn seated(t: &mut T, moves: &[Move]) {
    (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
    t.0.human = Some(Box::new(Human::new(0, moves.to_vec())));
}
#[test]
fn a_target_is_asked_for() {
    let play = |moves: &[Move]| {
        let mut t = T::of("gisa");
        t.put(1, "Scourge of Valkas", 1);
        t.put(2, "Dragon Tempest", 1);
        t.put(2, "Dragonlord's Servant", 1);
        t.put(0, "Swamp", 6);
        seated(&mut t, moves);
        t.hand(0, "Go for the Throat");
        t.cast(0);
        t
    };
    let t = play(&[]);
    let Some(Ask::Pick { title, options, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!() };
    assert_eq!((title.as_str(), options.len(), hint), ("Destroy which creature?", 2, vec![0]));
    let t = play(&[Move::Pick(vec![1])]);
    assert_eq!((t.n(1, "Scourge of Valkas"), t.n(2, "Dragonlord's Servant")), (1, 0));
}
#[test]
fn passing_for_longer() {
    // passed on turn 1 until the person's next turn: the next question is a block, a choice or a main phase of theirs
    let (pod, seat) = pod(0);
    let mut moves: Vec<Move> = vec![];
    for _ in 0..200 {
        let g = table(&pod, 0, seat, moves.clone(), None);
        let Some(a) = g.human.as_ref().unwrap().ask.clone() else { panic!("over too soon") };
        if let Ask::Act { .. } = a {
            let turn = g.turn;
            moves.push(Move::Pass(Pause::Mine));
            for _ in 0..50 {
                let g = table(&pod, 0, seat, moves.clone(), None);
                match g.human.as_ref().unwrap().ask.clone().unwrap() {
                    // (what aims at the person is still asked)
                    a @ Ask::Act { when: When::Respond, .. } => moves.push(a.hint()),
                    Ask::Act { .. } | Ask::Attack { .. } => { assert!(g.active == seat && g.turn > turn); return }
                    a => moves.push(a.hint()),
                }
            }
        }
        moves.push(a.hint());
    }
}
#[test]
fn the_same_answer_for_all_of_them() {
    let g = |m: &[Move]| {
        let mut t = T::of("gisa");
        t.put(1, "Dragon Tempest", 1);
        seated(&mut t, m);
        let o = [Pick::Text("a".into()), Pick::Text("b".into())];
        let v: Vec<usize> = (0..3).map(|_| t.0.choose(0, "Which", None, &o, |_| 0)).collect();
        (v, t.0.over)
    };
    assert_eq!(g(&[Move::Pick(vec![1])]), (vec![1, 0, 0], true));
    assert_eq!(g(&[Move::Same(vec![1])]), (vec![1, 1, 1], false));
}
/// `cargo test --profile quick many_seats -- --ignored --nocapture`: more of the same, and how many questions of each kind.
/// (`FROM=5000 COUNT=100`: which seeds; `RANDOM=1`: only the random answers, `DECK=magar`: the deck in the seat)
#[test]
#[ignore]
fn many_seats() {
    let env = |k: &str, n: u64| std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(n);
    let (from, count) = (env("FROM", 1000), env("COUNT", 340));
    for (auto, stops) in [(false, 3), (true, 2)] {
        if !auto && env("RANDOM", 0) == 1 { continue }
        let (mut n, mut won, mut turns, mut most) = (std::collections::BTreeMap::<String, usize>::new(), 0, 0, 0);
        let mut bad = vec![];
        for seed in from..from + count {
            let (pod, seat) = pod(seed);
            let a = if auto { Auto::Random(Rng(seed)) } else { Auto::Hints };
            let t = std::time::Instant::now();
            let Ok(g) = std::panic::catch_unwind(|| table(&pod, seed, seat, first(), Some(a.clone()))) else { bad.push(seed); continue };
            if t.elapsed().as_secs() > 1 { println!("seed {seed} {pod:?} seat {seat}: {:.1?}, {} turns", t.elapsed(), g.turn) }
            let asks = g.human.unwrap().auto.unwrap().1;
            most = most.max(asks.len());
            for a in asks {
                *n.entry(match a { Ask::Act { when, .. } => format!("{when:?}"), Ask::Attack { .. } => "Attack".into(), Ask::Block { .. } => "Block".into(), Ask::Pick { title, card, .. } => format!("pick: {title}{}", if title == "Choose one" { format!(" ({})", db().cards[card.unwrap() as usize].name) } else { String::new() }), _ => "?".into() }).or_default() += 1;
            }
            won += g.pl[seat as usize].alive as u32;
            turns += g.pl[seat as usize].out_turn.max(if g.pl[seat as usize].alive { g.turn } else { 0 });
            if std::panic::catch_unwind(|| plays(seed, a, stops)).is_err() { bad.push(seed) }
        }
        println!("{} won {won} of {count}, {:.1} rounds a game, at most {most} questions\n  {n:?}", if auto { "random" } else { "hints" }, turns as f32 / 4.0 / count as f32);
        assert!(bad.is_empty(), "{bad:?}");
    }
}
// --- late
/// Decks from anywhere, a person's seat with random answers, each game played again from its moves:
/// `PODS=DIR FROM=0 COUNT=75 GAMES=4 cargo test --profile quick seats_with_files -- --ignored --nocapture`, with four deck files for each pod, DIR/0-0.json to DIR/0-3.json and so on.
#[test]
#[ignore]
fn seats_with_files() {
    let env = |k: &str, n: u64| std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(n);
    let dir = std::env::var("PODS").expect("PODS");
    let (mut bad, mut n) = (vec![], 0);
    for p in env("FROM", 0)..env("FROM", 0) + env("COUNT", 75) {
        let files: Vec<String> = (0..4).map(|k| format!("{dir}/{p}-{k}.json")).collect();
        let db: &'static Db = Box::leak(Box::new(Db::load_with(".", &files, vec![]).unwrap()));
        for seed in 0..env("GAMES", 4) {
            let play = |moves: Vec<Move>, auto: Option<Auto>| {
                let mut g = Game::new(db, set(), &[0, 1, 2, 3], p * 1000 + seed);
                g.log = Some(vec![]);
                let mut h = Human::new((seed % 4) as u8, moves);
                h.auto = auto.map(|a| (a, vec![]));
                g.human = Some(Box::new(h));
                g.mulligans();
                g.play();
                g
            };
            let t = std::time::Instant::now();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut g = play(vec![], Some(Auto::Random(Rng(p * 1000 + seed + 1))));
                let h = g.human.take().unwrap();
                h.auto.unwrap().1.iter().for_each(sound);
                assert!(play(h.moves, None).log == g.log, "another game");
            }));
            n += 1;
            if r.is_err() { bad.push((p, seed)) }
            if t.elapsed().as_secs() > 20 { println!("pod {p} seed {seed}: {:.0?}", t.elapsed()) }
        }
    }
    println!("{n} games, bad: {bad:?}");
    assert!(bad.is_empty());
}
