// node tools/check_added.mjs [--dir site] [--phone] [--shots DIR]: adding a deck on the built page, as a person does it (Playwright with Chromium).
import http from "node:http"; import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module"; import assert from "node:assert/strict";
const { chromium } = createRequire(import.meta.url)("playwright");
const arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i < 0 ? d : process.argv[i + 1]; }, phone = process.argv.includes("--phone"), shots = arg("shots", null);
const dir = path.resolve(arg("dir", "site")), type = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
const server = http.createServer((q, r) => { const f = path.join(dir, decodeURIComponent(new URL(q.url, "http://x").pathname).replace(/\/$/, "/index.html")); if (!f.startsWith(dir) || !fs.existsSync(f)) return r.writeHead(404).end(); r.writeHead(200, { "content-type": type[path.extname(f)] ?? "text/plain" }); fs.createReadStream(f).pipe(r); }).listen(0);
await new Promise((ok) => server.on("listening", ok));
const base = `http://localhost:${server.address().port}/`, browser = await chromium.launch(), LIST = fs.readFileSync("tools/added_deck.txt", "utf8"), bad = [];
const view = { ...(phone ? { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } : { viewport: { width: 1280, height: 900 } }), deviceScaleFactor: shots ? 2 : 1 };
async function visitor() {
  const c = await browser.newContext(view), page = await c.newPage(); page.asked = [];
  page.on("pageerror", (e) => bad.push(`page error: ${e.message}`)); page.on("request", (r) => page.asked.push(r.url())); page.on("dialog", (d) => d.accept());
  if (!shots) await page.route(/scryfall/, (r) => r.abort());
  return page;
}
const ready = (page) => page.waitForFunction(() => document.querySelector("#roster button[data-s]") && !document.querySelector("#lobby").hidden, null, { timeout: 120000 });
const fits = async (page, what) => { const w = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth); if (w > 0) bad.push(`${what}: ${w} px too wide`); };
let k = 0; const shot = async (page, name, full = false) => { await fits(page, name); if (!shots) return; fs.mkdirSync(shots, { recursive: true }); await page.waitForTimeout(1200); await page.screenshot({ path: path.join(shots, `${phone ? "phone-" : ""}${String(++k).padStart(2, "0")}-${name}.png`), fullPage: full }); };
const report = (page) => page.locator("#report").innerText(), says = async (page, re) => { await page.waitForFunction((s) => new RegExp(s).test(document.querySelector("#report").innerText), re.source, { timeout: 60000 }); };

// nobody who adds no deck loads the library, or anything from outside but pictures
const a = await visitor(); await a.goto(base); await ready(a);
await a.waitForFunction(() => /400 quick games/.test(document.querySelector("#oddsnote").textContent), null, { timeout: 240000 });
assert.deepEqual(a.asked.filter((u) => /library\//.test(u)), [], "the library is loaded without need");
await shot(a, "lobby");

// the form: what is wrong is said at once
await a.click("#roster [data-add]"); await says(a, /cards work here/); await shot(a, "empty-form");
assert.ok(await a.locator("#save").isDisabled());
await a.fill("#list", "Commander\n1 Hazel of the Rootbloom\n\nDeck\n1 Sol Rign\n1 Lightning Bolt\n1 Black Lotus\n2 Skullclamp\n60 Forest"); await says(a, /Outside the commander/);
{ const t = await report(a); for (const x of [/66 cards: 34 are missing|67 cards|65 cards: 35 are missing/, /“Sol Rign”/, /Lightning Bolt/, /Banned in Commander: Black Lotus/, /More than one copy of Skullclamp/]) assert.match(t, x); } await shot(a, "wrong-list", true);
await a.click('[data-is="Sol Ring"]'); await a.waitForFunction(() => /1 Sol Ring\n/.test(document.querySelector("#list").value) && !/Sol Rign/.test(document.querySelector("#report").innerText));
await a.fill("#list", "1 Sol Ring\n99 Forest"); await says(a, /No commander/); assert.ok(await a.locator("#save").isDisabled());

// a whole deck, saved
await a.fill("#list", LIST); await says(a, /The list is in order/); await says(a, /as blanks/); await a.fill("#deckname", "Nuts <b>& bolts</b>"); await shot(a, "report", true);
await a.click("#save"); await a.waitForFunction(() => /Nuts <b>/.test(document.querySelector("#decklist h1")?.textContent ?? ""), null, { timeout: 120000 }); await shot(a, "deck");
const kept = await a.evaluate(() => JSON.parse(localStorage.getItem("podsim.decks"))); assert.equal(kept.length, 1);
if (a.asked.some((u) => !u.startsWith(base) && !/^https:\/\/(cards|api)\.scryfall\.(io|com)\//.test(u) && !u.startsWith("data:") && !u.startsWith("blob:"))) bad.push(`outside requests: ${a.asked.filter((u) => !u.startsWith(base) && !/scryfall|^data:/.test(u)).slice(0, 3)}`);

// its odds: precons, playgroup and bracket next to each other
await a.click('#decklist [data-do="odds"]'); await a.selectOption("#games", "500");
for (const f of ["precon", "playgroup", "tier", "any"]) { await a.click(`[data-field="${f}"]`); await a.waitForFunction(() => !document.querySelector("#run").disabled, null, { timeout: 400000 }); }
{ const t = await a.locator("#fields").innerText(); assert.equal(t.match(/500 games against three of/g)?.length, 4, t); assert.equal(t.match(/±/g).length, 4); assert.match(await a.locator("#fieldnote").innerText(), /24 of Hazel’s 100 cards.*blanks/); console.log(t.replace(/\n+/g, " ")); }
await a.locator("#one").scrollIntoViewIfNeeded(); await shot(a, "fields");
// for a deck of the page as well
await a.click("#fielddeck button"); await a.click('.picks [data-s="sai"]'); await a.click('[data-field="precon"]'); await a.waitForFunction(() => /500 games/.test(document.querySelector("#fields").innerText) && !document.querySelector("#run").disabled, null, { timeout: 400000 }); assert.ok(await a.locator("#fieldnote").isHidden());

// it is still there after a reload; a game with it, watched; its link in another browser
await a.reload(); await ready(a); assert.equal(await a.locator("#roster .tiers:last-child [data-s]").count(), 1);
await a.click("#roster .tiers:last-child [data-s]"); assert.match(await a.locator("#lobby .holes").innerText(), /blanks/); await shot(a, "lobby-with-it", true);
await a.click("#deal"); await a.waitForFunction(() => /with=/.test(location.hash) && document.querySelectorAll("#log li").length > 3, null, { timeout: 120000 });
await a.evaluate(() => { for (let i = 0; i < 25; i++) document.querySelector("#nextturn").click(); }); await shot(a, "table");
const link = a.url(), log = await a.locator("#log").innerText(), b = await visitor(); await b.goto(link); await b.waitForFunction(() => document.querySelectorAll("#log li").length > 3, null, { timeout: 120000 });
await b.evaluate(() => { for (let i = 0; i < 25; i++) document.querySelector("#nextturn").click(); }); assert.equal(await b.locator("#log").innerText(), log, "the link is another game");
assert.equal(await b.evaluate(() => localStorage.getItem("podsim.decks")), null, "a link leaves no deck behind unasked");
await b.click("#tab-decks"); await b.click("#deckpick .tiers:last-child [data-s]"); await b.click('[data-do="keep"]'); assert.equal((await b.evaluate(() => JSON.parse(localStorage.getItem("podsim.decks")))).length, 1);

// the deck's own link
await a.click("#tab-decks"); await a.click("#deckpick .tiers:last-child [data-s]");
const deckLink = await a.evaluate(async () => { let u; navigator.clipboard.writeText = async (x) => { u = x; }; document.querySelector('[data-do="link"]').click(); for (let i = 0; i < 100 && !u; i++) await new Promise((r) => setTimeout(r, 50)); return u; });
console.log(`a deck's link has ${deckLink.length} characters, a game's ${link.length}`);
const c = await visitor(); await c.goto(deckLink); await c.waitForFunction(() => !document.querySelector("#add").hidden && !document.querySelector("#save").disabled, null, { timeout: 120000 });
assert.equal(await c.locator("#deckname").inputValue(), "Nuts <b>& bolts</b>"); assert.match(await report(c), /The list is in order/);
await c.goto(base + "#deck=nonsense"); await ready(c);   // (the page loads itself again for a deck's link)

// changed, then deleted
await a.click('[data-do="edit"]'); await a.waitForFunction(() => !document.querySelector("#save").disabled); await a.fill("#deckname", "Squirrels"); await a.fill("#list", (await a.inputValue("#list")).replace("1 Sol Ring", "1 Forest")); await a.waitForTimeout(400);
await a.click("#save"); await a.waitForFunction(() => document.querySelector("#decklist h1")?.textContent === "Squirrels" && !document.querySelector("#decks").hidden, null, { timeout: 120000 });
{ const l = await a.evaluate(() => JSON.parse(localStorage.getItem("podsim.decks"))); assert.deepEqual(l.map((d) => [d.name, d.cards["Sol Ring"]]), [["Squirrels", undefined]]); }
await a.click('[data-do="remove"]'); await a.waitForFunction(() => JSON.parse(localStorage.getItem("podsim.decks")).length === 0, null, { timeout: 60000 }); await fits(a, "decks");
// old links go on working
const d = await visitor(); await d.goto(`${base}#pod=sai,wort,brago,giada&seed=5`); await d.waitForFunction(() => document.querySelectorAll("#log li").length > 3, null, { timeout: 120000 }); assert.ok(!d.asked.some((u) => /library\//.test(u)));
await browser.close(); server.close();
console.log(bad.length ? [...new Set(bad)].join("\n") : `adding a deck${phone ? " on a phone" : ""}: all well`); process.exit(bad.length ? 1 : 0);
