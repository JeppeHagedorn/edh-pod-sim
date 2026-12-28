// node tools/check_brackets.mjs [--shots DIR] [--dir site] [--only wide|phone]
// The brackets on the built page: badges, reasons, random pods by bracket, the note on mixed pods, ranking inside a bracket; wide and phone.
// Needs Playwright with Chromium. (No engine is needed for most of it, but the page starts one.)
import http from "node:http"; import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module";
const { chromium } = createRequire(import.meta.url)("playwright");
const arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i < 0 ? d : process.argv[i + 1]; };
const dir = path.resolve(arg("dir", "site")), shots = arg("shots", null), type = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
const server = http.createServer((q, r) => { const f = path.join(dir, decodeURIComponent(new URL(q.url, "http://x").pathname).replace(/\/$/, "/index.html")); if (!f.startsWith(dir) || !fs.existsSync(f)) return r.writeHead(404).end(); r.writeHead(200, { "content-type": type[path.extname(f)] ?? "text/plain" }); fs.createReadStream(f).pipe(r); }).listen(0);
await new Promise((ok) => server.on("listening", ok));
const D = Object.fromEntries(JSON.parse(fs.readFileSync(path.join(dir, "site.json"))).decks.map(([s, t]) => [s, JSON.parse(t)])), B = (s) => D[s].bracket, count = (b) => Object.keys(D).filter((s) => B(s) === b).length;
const bad = [], ok = (x, t) => { if (!x) bad.push(t); }, browser = await chromium.launch(), root = `http://localhost:${server.address().port}/`;
for (const [name, o] of [["wide", { viewport: { width: 1280, height: 900 } }], ["phone", { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true, colorScheme: "light" }]].filter(([n]) => [n, null].includes(arg("only", null)))) {
  const page = await browser.newPage({ ...o, deviceScaleFactor: 2 }); page.on("pageerror", (e) => bad.push(`${name}: ${e.message}`));
  if (!shots) await page.route(/scryfall|fonts\.g/, (r) => r.abort());
  const shot = async (n, full) => { if (shots) { fs.mkdirSync(shots, { recursive: true }); await page.waitForTimeout(1500); await page.screenshot({ path: path.join(shots, `${name}-${n}.png`), fullPage: !!full }); } };
  const fits = async (t) => ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${name}: ${t} is wider than the screen`);
  const low = Object.keys(D).filter((s) => B(s) === 2).slice(0, 3), high = Object.keys(D).find((s) => B(s) === 4);
  await page.addInitScript((p) => location.hash || location.protocol === "about:" || localStorage.setItem("podsim.pod", JSON.stringify(p)), [...low, high]);
  await page.goto(root); await page.waitForSelector("#lobby .seat .tier", { timeout: 60000 });
  const pod = () => page.evaluate(() => JSON.parse(localStorage.getItem("podsim.pod")));
  ok(await page.locator("#roster [data-s]").count() === Object.keys(D).length && await page.locator("#roster .tiers").count() === new Set(Object.values(D).map((d) => d.bracket)).size + 1, `${name}: the picker lacks decks or brackets`);
  ok(/mixes brackets 2 and 4/.test(await page.locator("#lobby .mixed").textContent()), `${name}: no word about brackets 2 and 4`);
  await fits("the lobby"); await shot("lobby", true);
  for (const v of ["", "one", "near", "2", "3", "4"]) for (const me of [false, true]) {
    await page.selectOption("#from", v);
    for (let k = 0; k < 8; k++) {
      await page.click(me ? "#others" : "#shuffle");
      const p = await pod(), b = p.map(B), lo = Math.min(...b), hi = Math.max(...b), all = new Set(p).size === 4;
      const others = p.slice(1), want = +v || B(p[0]);
      ok(all, `${name}: a deck twice in ${p}`);
      if (v === "near") ok(hi - lo <= 1, `${name}: neighbours ${p} (${b})`);
      if (v === "one" && (count(lo) >= 4)) ok(hi === lo || count(want) < 4, `${name}: one bracket ${p} (${b})`);
      if (+v && count(+v) >= 4) ok((me ? others : p).every((s) => B(s) === +v), `${name}: bracket ${v}: ${p} (${b})`);
      ok(await page.locator("#lobby .mixed").isVisible() === hi - lo > 1, `${name}: the note on ${p} (${b})`);
    }
  }
  await page.selectOption("#from", "");
  // who works with the keyboard stays where they were, although the boxes are drawn again
  const key = async (sel) => { await page.locator(sel).first().focus(); await page.keyboard.press("Enter"); }, focus = () => page.evaluate(() => JSON.stringify({ ...document.activeElement.dataset }));
  await page.click("#others"); const at = await page.locator("#seats [data-swap]").first().getAttribute("data-swap"), had = await pod(), other = Object.keys(D).find((s) => !had.includes(s));
  await key(`#seats [data-swap="${at}"]`); await key(`#dlg [data-s="${other}"]`);
  ok((await pod())[at] === other && await focus() === JSON.stringify({ swap: at }), `${name}: the focus after the dialog: ${await focus()}`);
  await key(`#roster [data-s="${had[1]}"]`); ok(await focus() === JSON.stringify({ s: had[1] }), `${name}: the focus in the lobby's picker: ${await focus()}`);
  await page.click("#seats [data-swap]"); ok(await page.locator("#dlg .tiers").count() > 1, `${name}: no brackets in the dialog`); await fits("the dialog"); await shot("dialog"); await page.click("#dlg .close");
  await page.click("#tab-decks");
  for (const s of Object.keys(D)) {
    await page.click(`#deckpick [data-s="${s}"]`); const t = await page.locator(".deckhead").textContent();
    ok(t.includes(D[s].bracket_why) && t.includes(`Bracket ${B(s)}`), `${name}: no reason for ${s}`);
  }
  await key('#deckpick [data-s="wort"]'); ok(await focus() === JSON.stringify({ s: "wort" }) && await page.locator('#deckpick [aria-pressed="true"]').getAttribute("data-s") === "wort", `${name}: the focus in the Decks picker: ${await focus()}`);
  await page.click('#deckpick [data-s="shigeki"]'); ok(await page.locator(".changer").count() === 3, `${name}: Shigeki's Game Changers`);
  await fits("the list"); await shot("deck"); await page.locator("#tiers summary").focus(); await page.keyboard.press("Enter"); ok(await page.locator("#tiers dl").isVisible(), `${name}: what the brackets mean`); await fits("the meanings"); await shot("meaning");
  if (shots) { await page.locator(".changer").first().scrollIntoViewIfNeeded(); await shot("changers"); }
  await page.click("#tab-odds"); await page.click("#halt").catch(() => {});
  for (const b of new Set(Object.values(D).map((d) => d.bracket))) {
    await page.selectOption("#games", "500"); await page.selectOption("#tier", String(b)); await page.click("#every");
    await page.waitForFunction((b) => document.querySelector("#oddstitle").textContent.includes(`in bracket ${b}`) && document.querySelectorAll("#oddsout .bar").length, b, { timeout: 900000 });
    ok(await page.locator("#oddsout .bar").count() === count(b), `${name}: ranking bracket ${b}`); await fits("the ranking");
    if (b === 3) { await page.waitForTimeout(12000); await shot("rank"); }
    await page.click("#halt").catch(() => {});
  }
  // what the ranking says while it runs: a dash for a deck without games, a leader only when it is one
  await page.evaluate(() => { window.said = []; new MutationObserver(() => said.push([document.querySelector("#oddstitle").textContent, [...document.querySelectorAll("#oddsout .bar output")].map((o) => o.textContent)])).observe(document.querySelector("#oddsout"), { childList: true }); });
  await page.selectOption("#games", "500"); await page.selectOption("#tier", ""); await page.click("#every");
  await page.waitForFunction(() => window.said.length > 6 || /^500 of/.test(document.querySelector("#oddsout .dim")?.textContent ?? ""), null, { timeout: 600000 }); await page.click("#halt").catch(() => {});
  const said = await page.evaluate(() => window.said);
  ok(/^No clear leader yet/.test(said[0][0]), `${name}: a winner after a few games: ${said[0][0]}`);
  ok(said[0][1].some((o) => o.startsWith("–")) && !said.some((x) => x[1].some((o) => /±100|NaN/.test(o))), `${name}: decks without games: ${said[0][1]}`);
  // an old link
  await page.goto("about:blank"); await page.goto(`${root}#pod=wort,giada,gisa,lathliss&seed=5`); await page.waitForSelector("#table:not([hidden]) .mat", { timeout: 60000 });
  ok(await page.locator("#mats .mat").count() === 4, `${name}: an old link`);
  await page.close();
}
await browser.close(); server.close();
console.log(bad.length ? [...new Set(bad)].slice(0, 25).join("\n") : "brackets on the page: fine"); process.exit(bad.length ? 1 : 0);
