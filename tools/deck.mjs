// node tools/deck.mjs LIST.txt [--out my.json] [--name NAME] [--commander "NAME"] [--partner "NAME"] [--fill mix|cyclers|blanks]
// What the page says about a pasted list, and the deck file for the engine: podsim run my.json,sai,wort,giada
// --fill: what stands in for the cards that don't work yet (web/deck.js, `fillers`)
import fs from "node:fs"; import path from "node:path"; import { fileURLToPath } from "node:url";
import { FILL, FILLS, Library, build, demands, drift, file, fillers, misleads, missing } from "../web/deck.js";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), ".."), json = (p) => JSON.parse(fs.readFileSync(path.join(root, p), "utf8"));
export const library = () => new Library({
  works: json("data/library/works.json"), parts: json("data/library/parts.json"), blanks: json("data/library/blanks.json"), names: json("data/library/names.json"), combos: json("data/library/combos.json"), oracle: json("data/oracle.json"), brackets: json("data/brackets.json"),
  hand: Object.assign({}, ...fs.readdirSync(path.join(root, "data/cards")).map((f) => json(`data/cards/${f}`).cards)),
});
if (process.argv[1] && fs.realpathSync(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const arg = (k) => { const i = process.argv.indexOf(`--${k}`); return i < 0 ? null : process.argv[i + 1]; };
  if (!process.argv[2] || process.argv[2].startsWith("--")) { console.error("node tools/deck.mjs LIST.txt [--out my.json] [--name NAME] [--commander NAME] [--partner NAME] [--fill mix|cyclers|blanks]"); process.exit(2); }
  const fill = arg("fill") ?? FILL; if (!FILLS.includes(fill)) { console.error(`--fill: ${FILLS.join(", ")}`); process.exit(2); }
  const lib = library(), d = build(lib, fs.readFileSync(process.argv[2], "utf8"), { fill, name: arg("name") ?? "", commander: arg("commander") ? [arg("commander"), arg("partner")] : null });
  console.log(`${d.name || "(no name)"}: ${[d.commander, d.partner].filter(Boolean).join(" and ") || "no commander"}, ${d.size} cards${d.left ? `, ${d.left} of the sideboard left out` : ""}`);
  for (const p of d.problems) console.log(`${p.stop ? "!!" : " !"} ${p.text}`);
  for (const u of d.unknown) if (u.like.length) console.log(`   ${u.name}: ${u.like.join(", ")}?`);
  if (d.commander) {
    const r = demands(lib, d);
    console.log(`works exactly: ${d.exact.n}; nearly: ${d.near.n}; but for a line: ${d.part.n}; as blanks: ${d.blank.n} | bracket ${r.floor} or more by the rules alone${r.why.map((w) => `; ${w}`).join("")}`);
    if (d.bracket) console.log(`the list itself says bracket ${d.bracket}`);
    if (misleads(d)) console.log(`the page gives no win rate, it would mislead: ${misleads(d)}`); else if (missing(d).much) console.log(drift(d, "What is missing"));
    for (const x of r.ask) console.log(`  ? ${x}`);
    if (!process.argv.includes("--short")) for (const c of d.part.cards) console.log(`  / ${c.name} lacks: ${c.missing.join(" | ")}`);
    if (!process.argv.includes("--short")) for (const [l, t] of [[d.near, "~"], [d.blank, "-"]]) for (const c of l.cards) console.log(`  ${t} ${c.name}: ${c.why}`);
  }
  if (d.commander && missing(d).rest && fill !== "blanks") { const l = fillers(lib, d, fill); console.log(`${l.reduce((a, s) => a + s.n, 0)} stand-ins${l.length ? `: ${l.map((s) => `${s.n > 1 ? `${s.n} ` : ""}${s.name}`).join("; ")}` : ""}`); }
  if (arg("out")) { if (d.stop) process.exit(1); fs.writeFileSync(arg("out"), JSON.stringify(file(lib, d, fill))); }
  process.exit(d.stop ? 1 : 0);
}
