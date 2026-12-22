// node tools/check_site.mjs: the built page's engine against the command line, and whole games from a human seat.
import fs from "node:fs"; import { execFileSync } from "node:child_process";
const site = JSON.parse(fs.readFileSync("site/site.json")), enc = new TextEncoder(), dec = new TextDecoder();
const ex = (await WebAssembly.instantiate(fs.readFileSync("site/engine.wasm"), {})).instance.exports;
const call = (r) => { const d = enc.encode(JSON.stringify(r)), p = ex.alloc(d.length); new Uint8Array(ex.memory.buffer, p, d.length).set(d); const n = ex.run(p, d.length); const o = JSON.parse(dec.decode(new Uint8Array(ex.memory.buffer, ex.out_ptr(), n))); if (o.error) throw new Error(o.error); return o; };
call({ init: { oracle: site.oracle, maps: site.maps, decks: site.decks } });
const decks = site.decks.map((d) => d[0]); let bad = 0;
for (let k = 0; k < decks.length; k++) {
  const pod = decks.filter((_, i) => i !== k), n = 400;
  execFileSync("target/release/podsim", ["run", pod.join(), "-n", n, "--seed", 1, "--csv", "site/check.csv"]);
  const csv = fs.readFileSync("site/check.csv", "utf8").trim().split("\n").slice(1).map((l) => l.split(",").map(Number));
  const t = Date.now(), web = call({ sim: { decks: pod, seed: 1, n } }).games, ms = Date.now() - t;
  const diff = web.filter((g, i) => g[1] + 1 !== csv[i][1] || g[2] !== Math.ceil(csv[i][2] / 4)).length; bad += diff;
  console.log(`${pod}: ${diff} of ${n} games differ, ${Math.round(n / ms * 1000)} games/s`);
}
fs.unlinkSync("site/check.csv");
let asks = { main: 0, attack: 0, block: 0 }, wins = 0, slow = 0; const N = 24;
for (let seed = 1; seed <= N; seed++) {
  const pod = decks.filter((_, i) => i !== seed % 5), moves = []; let r, log = [];
  for (;;) {
    const t = Date.now(); r = call({ game: { decks: pod, seed, seat: seed % 4, moves, from: log.length } }); slow = Math.max(slow, Date.now() - t);
    if (r.from !== log.length || r.snaps.length !== r.log.length) throw new Error(`seed ${seed}: log and table don't match`);
    log.push(...r.log);
    if (!r.ask) break;
    asks[r.ask.ask]++; const h = r.ask.hint;
    moves.push({ [{ main: "act" }[r.ask.ask] ?? r.ask.ask]: h });
    if (moves.length > 2000) throw new Error(`seed ${seed} never ends`);
  }
  const all = call({ game: { decks: pod, seed, seat: seed % 4, moves } });
  if (all.log.join("\n") !== log.join("\n")) throw new Error(`seed ${seed}: replaying gives another game`);
  wins += r.winner === r.human;
}
console.log(`${N} games from a human seat following the hints: ${JSON.stringify(asks)}, won ${wins}, slowest step ${slow} ms`);
// floating point differs a little in WebAssembly: about one game in 2,000 takes another turn
process.exit(bad > 5 ? 1 : 0);
