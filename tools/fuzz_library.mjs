// node tools/fuzz_library.mjs [--pods 50] [--games 8] [--seed 1] [--exe target/release/podsim] [--slow 20000]
// Random decks from the library at one table: does a converted card stop the engine? Names the pod, the seed and the message; exit 1 if any does.
// --partial: decks of the cards that work but for a line (data/library/parts.json), as many as there are in their colours, commanders too.
// Each deck has 63 different cards that nobody has mapped by hand, so 50 pods try all of them once.
import { spawn } from "node:child_process"; import fs from "node:fs"; import path from "node:path"; import { fileURLToPath } from "node:url"; import readline from "node:readline";
import { library } from "./deck.mjs"; import { file } from "../web/deck.js";
const arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i < 0 ? d : process.argv[i + 1]; };
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), ".."), lib = library(), pods = +arg("pods", 50), games = +arg("games", 8), slow = +arg("slow", 20000);
let dice = +arg("seed", 1) * 7919 + 1; const rnd = (n) => (dice = dice * 48271 % 2147483647) % n;
const text = (p) => fs.readFileSync(path.join(root, p), "utf8"), maps = fs.readdirSync(path.join(root, "data/cards")).map((f) => [f, text(`data/cards/${f}`)]), oracle = text("data/oracle.json");
const of = process.argv.includes("--partial") ? lib.parts : lib.works, works = Object.keys(of).filter((n) => of[n][6] && !/Land/.test(of[n][1])), whole = Object.keys(lib.works).filter((n) => lib.works[n][6] && !/Land/.test(lib.works[n][1])), leads = works.filter((n) => of[n][5]?.c && of[n][4].length > 1), used = new Set();
function deck(k) {
  const commander = leads[rnd(leads.length)], own = of[commander][4], fits = (n) => n !== commander && [...lib.at(n)[4]].every((c) => own.includes(c)), all = works.filter(fits), cards = {};
  if (all.length < 80) all.push(...whole.filter(fits));
  // cards that no deck has had yet go first
  const fresh = all.filter((n) => !used.has(n));
  while (Object.keys(cards).length < 63) { const l = fresh.length ? fresh : all, [n] = l.splice(rnd(l.length), 1); cards[n] = 1; used.add(n); }
  [...own].forEach((c, i) => { cards[{ W: "Plains", U: "Island", B: "Swamp", R: "Mountain", G: "Forest" }[c]] = Math.floor(36 / own.length) + (i < 36 % own.length); });
  return [`f${k}`, JSON.stringify(file(lib, { name: "f", commander, partner: null, cards, colors: own }))];
}
let bad = 0, played = 0, seats = 0;
for (let p = 0; p < pods; p++) {
  const decks = [0, 1, 2, 3].map(deck), names = decks.map((d) => d[0]), child = spawn(path.join(root, arg("exe", "target/release/podsim")), ["json"], { stdio: ["pipe", "pipe", "pipe"] });
  let err = "", wait; child.stderr.on("data", (d) => { err += d; }); const lines = readline.createInterface({ input: child.stdout }); lines.on("line", (l) => wait(l)); child.stdin.on("error", () => {});
  let gone; const end = new Promise((ok) => child.on("exit", () => { gone = true; ok(null); }));
  const ask = (r) => { let t; const a = new Promise((ok) => { wait = ok; }); child.stdin.write(JSON.stringify(r) + "\n"); return Promise.race([a, end, new Promise((ok) => { t = setTimeout(() => ok("slow"), slow); })]).finally(() => clearTimeout(t)); };
  const i = JSON.parse(await ask({ init: { oracle, maps, decks } }) ?? "{}"), lost = (i.cards ?? []).filter((c) => c[7]);
  if (i.error || lost.length) { bad++; console.log(`pod ${p}: ${i.error ?? lost.map((c) => `${c[0]}: ${c[4]}`).join("; ")}`); }
  for (let s = 1; s <= games && !gone; s++) {
    const r = await ask({ sim: { decks: names, seed: s, n: 1 } });
    if (r === "slow" || r === null || JSON.parse(r).error) { bad++; fs.mkdirSync(path.join(root, "target/fuzz"), { recursive: true }); decks.forEach(([n, t]) => fs.writeFileSync(path.join(root, `target/fuzz/${p}-${n}.json`), t)); console.log(`pod ${p} (target/fuzz/${p}-*.json), seed ${s}: ${r === "slow" ? `more than ${slow / 1000} s` : (err.match(/panicked[^]*?(?=\nnote|$)/)?.[0] ?? r ?? err).trim().replace(/\s+/g, " ").slice(0, 300)}`); break; }
    played++;
  }
  // one game from a person's seat, by the suggestions
  for (let moves = [], from = 0, r; !gone && moves.length < 3000;) {
    r = await ask({ game: { decks: names, seed: 99, seat: p % 4, moves, from } }); const o = r && r !== "slow" ? JSON.parse(r) : null;
    if (!o || o.error) { bad++; fs.mkdirSync(path.join(root, "target/fuzz"), { recursive: true }); decks.forEach(([n, t]) => fs.writeFileSync(path.join(root, `target/fuzz/${p}-${n}.json`), t)); console.log(`pod ${p}, a person's seat, move ${moves.length}: ${r === "slow" ? "slow" : (err || o?.error || "").trim().replace(/\s+/g, " ").slice(0, 300)}`); break; }
    if (!o.ask) { seats++; break; } if (o.ask.hint == null) { bad++; console.log(`pod ${p}: no suggestion in ${JSON.stringify(o.ask).slice(0, 300)}`); break; }
    from = o.from + o.log.length; moves.push({ [o.ask.ask]: o.ask.hint });
  }
  child.kill();
}
console.log(`${played} games of ${pods} pods and ${seats} from a person's seat, ${used.size} of ${works.length} converted cards; ${bad} pods with trouble`); process.exit(bad ? 1 : 0);
