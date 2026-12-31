// node tools/play_page.mjs [--pod a,b,c,d] [--seed 1] [--seat 0] [--phone] [--moves 2000] [--shots DIR] [--dir site] [--wild] [--add LIST.txt,LIST2.txt]
// Plays a whole game on the built page by clicking what is suggested, and checks on the way that nothing is wider than the screen,
// that the panel's buttons can be hit, and that undo leads back to the same question. Needs Playwright with Chromium.
// --add LIST.txt: adds this deck first, as a person does; "added" in --pod is that deck, "added2" that of a second list after a comma.
// --wild: every other time it clicks on anything that can be chosen (table, hand, sheet, panel) instead of the suggestion.
import http from "node:http"; import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module";
const { chromium } = createRequire(import.meta.url)("playwright");
const arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i < 0 ? d : process.argv[i + 1]; }, has = (k) => process.argv.includes(`--${k}`);
const dir = path.resolve(arg("dir", "site")), type = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
const server = http.createServer((q, r) => { const f = path.join(dir, decodeURIComponent(new URL(q.url, "http://x").pathname).replace(/\/$/, "/index.html")); if (!f.startsWith(dir) || !fs.existsSync(f)) return r.writeHead(404).end(); r.writeHead(200, { "content-type": type[path.extname(f)] ?? "text/plain" }); fs.createReadStream(f).pipe(r); }).listen(0);
await new Promise((ok) => server.on("listening", ok));
const phone = has("phone"), browser = await chromium.launch(), page = await browser.newPage(phone ? { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } : { viewport: { width: 1280, height: 900 } });
const bad = [], asked = {}, shots = arg("shots", null), shot = new Set(); page.on("pageerror", (e) => bad.push(`page error: ${e.message}`));
// the suggestion doesn't need the pictures
if (!shots) await page.route(/scryfall|fonts\.g/, (r) => r.abort());
await page.addInitScript(() => { if (location.protocol !== "about:") localStorage.setItem("podsim.speed", "4"); });
let pod = arg("pod", "wort,giada,gisa,lathliss");
for (const [k, list] of (arg("add", null)?.split(",") ?? []).entries()) {
  await page.goto(`http://localhost:${server.address().port}/`); await page.locator("#roster [data-add]").click({ timeout: 120000 }); await page.fill("#list", fs.readFileSync(list, "utf8"));
  await page.locator("#save:not(:disabled)").click({ timeout: 60000 }); await page.waitForFunction((n) => (JSON.parse(localStorage.getItem("podsim.decks") ?? "null")?.length ?? Object.keys(JSON.parse(localStorage.getItem("podsim.decks") ?? "{}")).length) > n && !document.querySelector("#decks").hidden, k, { timeout: 120000 });
  const slug = await page.evaluate(() => document.querySelector("#deckpick [aria-pressed=true]").dataset.s); pod = pod.split(",").map((s) => s === (k ? `added${k + 1}` : "added") ? slug : s).join(); await page.goto("about:blank");
}
const seed = arg("seed", "1");
await page.goto(`http://localhost:${server.address().port}/#pod=${pod}&seed=${seed}&seat=${arg("seat", "0")}`);
const state = () => page.evaluate(() => ({ n: +(document.querySelector("#dock").dataset.n ?? 0), ask: document.querySelector("#dock").dataset.ask ?? null, title: document.querySelector("#dock h3")?.textContent, end: !document.querySelector("#end").hidden }));
const waitFor = async (f) => { for (let t = Date.now(); Date.now() - t < 120000; await page.waitForTimeout(25)) { const s = await state(); if (s.end || s.ask && f(s)) return s; await page.evaluate(() => document.querySelector("#skip")?.click()); } throw new Error(`no question after two minutes: ${JSON.stringify(await state())}`); };
const press = (sel) => page.locator(sel).first().click();
const wild = has("wild"); let dice = +seed + 1; const rnd = () => (dice = dice * 48271 % 2147483647) / 2147483647;
let s = await waitFor(() => true), slow = 0, back = 0; const max = +arg("moves", 2000), t0 = Date.now();
while (!s.end && s.n < max) {
  asked[s.ask] = (asked[s.ask] ?? 0) + 1;
  const w = await page.evaluate(() => ({ wide: document.documentElement.scrollWidth - innerWidth, low: [...document.querySelectorAll("#dock .panel button:not(.about)")].filter((b) => b.offsetHeight < 40).map((b) => b.textContent), none: !document.querySelector("#dock .main:not(:disabled), #dock .sug, #dock .hinted") }));
  const over = await page.evaluate(() => { const r = (e) => e?.getBoundingClientRect(), t = r(document.querySelector("#dock h3")), d = r(document.querySelector("#dock")), m = r(document.querySelector("#dock .acts")), s = r(document.querySelector("#dock .side"));
    return !t ? "" : m.bottom > d.bottom + 1 ? "buttons cut off" : t.right > s.left + 1 && t.bottom > s.top + 1 && s.bottom > t.top + 1 ? "title under the buttons" : ""; });
  if (over) bad.push(`${s.ask} ${s.n}: ${over}`);
  if (w.wide > 0) bad.push(`${s.ask} ${s.n}: ${w.wide} px too wide`);
  if (w.low.length) bad.push(`${s.ask} ${s.n}: low buttons ${w.low}`);
  if (w.none) bad.push(`${s.ask} ${s.n}: nothing to press`);
  if (shots && !shot.has(s.ask + s.title)) { shot.add(s.ask + s.title); fs.mkdirSync(shots, { recursive: true }); await page.waitForTimeout(900); await page.screenshot({ path: path.join(shots, `${String(s.n).padStart(3, "0")}-${s.ask}.png`) }); }
  await page.waitForTimeout(310);
  const t = Date.now(), n = s.n;
  if (wild && n % 2) {
    // up to a dozen clicks, then the suggestion after all
    for (let k = 0; k < 12 && (await state()).n === n && !(await state()).end; k++) {
      await page.evaluate((x) => {
        const l = [...document.querySelectorAll("#mats .perm.lit, #mats .mat.target, #dock [data-hand], #dock [data-opt], #dock [data-act], #dock [data-b], #dock .main, #dock [data-do=ever], #sheet [data-opt]")].filter((b) => !b.disabled && b.offsetParent);
        l[Math.floor(x * l.length)]?.click();
      }, rnd());
      await page.waitForTimeout(320);
      for (let t = 0; t < 400 && await page.locator("#dock.busy").count(); t++) await page.waitForTimeout(25);
    }
  }
  if ((await state()).n !== n || !(await state()).ask) {}
  else if (await page.locator("#dock .sug").count()) { await press("#dock .sug"); if (/attack|block/.test(s.ask)) await press("#dock .acts .main"); }
  else await press("#dock .hinted, #dock .main");
  let was = s; s = await waitFor((x) => x.n > n); slow = Math.max(slow, Date.now() - t);
  if (!s.end && n >= back) { // there and back, now and then
    back = n + 25;
    await page.waitForTimeout(310); await press('#dock [data-do="undo"]');
    const m = s.n - 1, u = await waitFor((x) => x.n === m); if (u.ask !== was.ask || u.title !== was.title) bad.push(`undo at ${n}: ${JSON.stringify(u)} for ${JSON.stringify(was)}`);
    s = u;
  }
}
const end = s.end ? await page.locator("#end h2").textContent() : "stopped";
// the buttons at the end: in sight without scrolling, with nothing over them
if (s.end) for (const [width, height] of phone ? [[390, 844], [360, 740], [390, 664]] : [[0, 0]]) {
  if (width) await page.setViewportSize({ width, height });
  await page.waitForTimeout(100);
  const hid = await page.evaluate(() => { scrollTo(0, 0); return [...document.querySelectorAll("#end button")].filter((b) => { const r = b.getBoundingClientRect(), e = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !b.contains(e); }).map((b) => b.textContent); });
  if (hid.length) bad.push(`the end at ${width}x${height}: out of reach ${hid}`);
  if (shots) await page.screenshot({ path: path.join(shots, `end${width ? `-${width}x${height}` : ""}.png`) });
}
if (s.end && await page.locator("#look").count()) {
  await press("#look");
  if (await page.evaluate(() => !document.querySelector("#end").hidden || !document.querySelector("#mats").offsetHeight || !document.querySelector("#dock").offsetHeight)) bad.push("the final table doesn't show");
}
console.log(`${pod}, seed ${seed}: ${end} after ${s.n || Object.values(asked).reduce((a, b) => a + b, 0)} answers in ${Math.round((Date.now() - t0) / 1000)} s (slowest ${slow} ms): ${JSON.stringify(asked)}`);
if (bad.length) console.log([...new Set(bad)].slice(0, 20).join("\n"));
await browser.close(); server.close(); process.exit(bad.length ? 1 : 0);
