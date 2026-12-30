// node tools/check_site.mjs: the built page's engine against the command line, and whole games from a human seat.
import fs from "node:fs"; import path from "node:path"; import { execFileSync } from "node:child_process";
const site = JSON.parse(fs.readFileSync("site/site.json")), enc = new TextEncoder(), dec = new TextDecoder();
const ex = (await WebAssembly.instantiate(fs.readFileSync("site/engine.wasm"), {})).instance.exports;
const call = (r) => { const d = enc.encode(JSON.stringify(r)), p = ex.alloc(d.length); new Uint8Array(ex.memory.buffer, p, d.length).set(d); const n = ex.run(p, d.length); const o = JSON.parse(dec.decode(new Uint8Array(ex.memory.buffer, ex.out_ptr(), n))); if (o.error) throw new Error(o.error); return o; };
// a deck as somebody adds it, made by the page's own code from the page's own library: it sits in one of the pods and in some of the games below
const { Library, build, file } = await import(path.resolve("site/deck.js")), lib = new Library({ ...Object.fromEntries(["works", "parts", "blanks", "names", "combos"].map((n) => [n, JSON.parse(fs.readFileSync(`site/library/${n}.json`))])),
  oracle: JSON.parse(site.oracle), hand: Object.assign({}, ...site.maps.map(([, t]) => JSON.parse(t).cards)), brackets: site.brackets.rules });
const LIST = fs.readFileSync("tools/added_deck.txt", "utf8"), added = build(lib, LIST); if (added.problems.length || !added.blank.n) throw new Error(`the added deck: ${JSON.stringify(added.problems)}, ${added.blank.n} blanks`);
const mine = ["added", JSON.stringify(file(lib, added))]; fs.mkdirSync("target", { recursive: true }); fs.writeFileSync("target/added.json", mine[1]);
{ const n = call({ init: { oracle: site.oracle, maps: site.maps, decks: [...site.decks, mine] } }), l = n.cards.filter((c) => c[7]).length; if (l !== added.blank.cards.length) throw new Error(`${l} blanks in the engine, ${added.blank.cards.length} on the page`); console.log(`added deck: ${added.exact.n} cards work exactly, ${added.near.n} nearly, ${added.blank.n} are blanks; ${n.subtypes} of 128 subtypes`); }
const decks = site.decks.map((d) => d[0]); let bad = 0;
// every deck sits in two of the pods
const N0 = decks.length, pods = Array.from({ length: Math.ceil(N0 / 2) }, (_, k) => [0, 1, 3, 6].map((j) => decks[(2 * k + j) % N0]));
pods.push(["added", decks[0], decks[5], decks[9]]);
for (const pod of pods) {
  const n = 40;
  execFileSync("target/release/podsim", ["run", pod.map((s) => s === "added" ? "target/added.json" : s).join(), "-n", n, "--seed", 1, "--csv", "site/check.csv"]);
  const csv = fs.readFileSync("site/check.csv", "utf8").trim().split("\n").slice(1).map((l) => l.split(",").map(Number));
  const t = Date.now(), web = call({ sim: { decks: pod, seed: 1, n } }).games, ms = Date.now() - t;
  const diff = web.filter((g, i) => g[1] + 1 !== csv[i][1] || g[2] !== Math.ceil(csv[i][2] / 4)).length; bad += diff;
  console.log(`${pod}: ${diff} of ${n} games differ, ${Math.round(n / ms * 1000)} games/s`);
}
fs.unlinkSync("site/check.csv");
let asks = {}, wins = 0, slow = 0; const N = 24;
for (let seed = 1; seed <= N; seed++) {
  const pod = pods[seed % pods.length], moves = []; let r, log = [], snaps = [];
  for (;;) {
    const t = Date.now(); r = call({ game: { decks: pod, seed, seat: seed % 4, moves, from: log.length } }); slow = Math.max(slow, Date.now() - t);
    if (r.from !== log.length || r.snaps.length !== r.log.length) throw new Error(`seed ${seed}: log and table don't match`);
    log.push(...r.log); snaps.length = r.from; snaps.push(r.first, ...r.snaps);
    // the first games: the table and the question are those of a game played from the start
    if (seed <= 6 || !moves.length) {
      const f = call({ game: { decks: pod, seed, seat: seed % 4, moves, fresh: true } });
      if (JSON.stringify([f.first, ...f.snaps]) !== JSON.stringify(snaps) || JSON.stringify([f.ask, f.fights, f.winner]) !== JSON.stringify([r.ask, r.fights, r.winner]) || f.log.join("\n") !== log.join("\n")) throw new Error(`seed ${seed}, move ${moves.length}: the page's table is not the game's`);
      // (that one is kept now: on from the last move, one less, as after an undo)
      if (moves.length % 9 === 8) call({ game: { decks: pod, seed, seat: seed % 4, moves: moves.slice(0, -5) } });
    }
    if (!r.ask) break;
    const a = r.ask, kind = a.when ?? a.ask; asks[kind] = (asks[kind] || 0) + 1;
    // every kind of question is answered by {its name: its hint}
    if (a.hint == null || (a.ask === "act" ? !a.choices[a.hint] : a.ask === "pick" && !(a.hint.length >= a.min && a.hint.length <= a.max && a.hint.every((k) => a.options[k])))) throw new Error(`seed ${seed}: no hint in ${JSON.stringify(a)}`);
    moves.push({ [a.ask]: a.hint });
    if (moves.length > 2000) throw new Error(`seed ${seed} never ends`);
  }
  const all = call({ game: { decks: pod, seed, seat: seed % 4, moves, fresh: true } });
  if (all.log.join("\n") !== log.join("\n")) throw new Error(`seed ${seed}: replaying gives another game`);
  wins += r.winner === r.human;
}
console.log(`${N} games from a human seat following the hints: ${JSON.stringify(asks)}, won ${wins}, slowest step ${slow} ms`);
// Monte Carlo: thinking a few decisions at a time is the same game as in one go, and as on the command line
{
  const g = { decks: decks.slice(0, 4), seed: 3, seat: null, mc: { decks: [false, true, false, false], rollouts: 6 } }, t = Date.now();
  let tape = [], log = [], r, n = 0;
  do { r = call({ game: { ...g, tape, from: log.length, think: 3 } }); tape = r.tape; log.push(...r.log); n++; } while (r.ask);
  const ms = Date.now() - t, all = call({ game: { ...g, think: 1e6, fresh: true } });
  const cli = execFileSync("target/release/podsim", ["watch", g.decks.join(), "--seed", 3, "--mc", "2", "--rollouts", "6"]).toString().trim().split("\n").slice(0, -1);
  if (all.log.join() !== log.join()) throw new Error("Monte Carlo in steps gives another game");
  console.log(`Monte Carlo: ${tape.length} decisions in ${n} steps, ${Math.round(ms / tape.length)} ms each; command line ${cli.join() === log.join() ? "the same" : "DIFFERENT"}`);
}
// floating point differs a little in WebAssembly: about one game in 2,000 takes another turn, with added decks one in 330 (2 of 800, 2 of 520)
process.exit(bad > 5 ? 1 : 0);
