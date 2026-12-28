// node tools/check_added.mjs [--dir site] [--phone] [--shots DIR]: adding a deck on the built page, as a person does it (Playwright with Chromium).
import http from "node:http"; import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module"; import assert from "node:assert/strict";
const { chromium } = createRequire(import.meta.url)("playwright");
const arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i < 0 ? d : process.argv[i + 1]; }, phone = process.argv.includes("--phone"), shots = arg("shots", null);
const dir = path.resolve(arg("dir", "site")), type = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
let down = false;   // the library, for a while
const server = http.createServer((q, r) => { if (down && /library\//.test(q.url)) return r.writeHead(503).end(); const f = path.join(dir, decodeURIComponent(new URL(q.url, "http://x").pathname).replace(/\/$/, "/index.html")); if (!f.startsWith(dir) || !fs.existsSync(f)) return r.writeHead(404).end(); r.writeHead(200, { "content-type": type[path.extname(f)] ?? "text/plain" }); fs.createReadStream(f).pipe(r); }).listen(0);
await new Promise((ok) => server.on("listening", ok));
const base = `http://localhost:${server.address().port}/`, browser = await chromium.launch(), LIST = fs.readFileSync("tools/added_deck.txt", "utf8"), bad = [];
const view = { ...(phone ? { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true } : { viewport: { width: 1280, height: 900 } }), deviceScaleFactor: shots ? 2 : 1 };
async function visitor(c = null) {
  c ??= await browser.newContext(view); const page = await c.newPage(); page.asked = [];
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
await a.waitForFunction(() => /400 quick games/.test(document.querySelector("#oddsnote").textContent), null, { timeout: 1200000 });
assert.deepEqual(a.asked.filter((u) => /library\//.test(u)), [], "the library is loaded without need");
await shot(a, "lobby");

// the form: what is wrong is said at once
await a.click("#roster [data-add]"); await says(a, /cards work here/); await shot(a, "empty-form");
assert.ok(await a.locator("#save").isDisabled());
// lists to start from
assert.equal(await a.locator("[data-list]").count(), 6);
for (const [i, n] of (await a.locator("[data-list]").allInnerTexts()).entries()) { await a.click(`[data-list="${i}"]`); await says(a, /The list is in order/); assert.equal(await a.locator("#deckname").getAttribute("placeholder"), n); const t = await report(a), no = /No win rate for this deck, because it would mislead: (.*?)\. You can/.exec(t)?.[1] ?? ""; console.log(`${n}: ${t.match(/\d+ of 100 cards work/)[0]}; ${no ? `no win rate, ${no}` : "a win rate"}`); const blanks = +t.match(/(\d+) as blanks/)[1]; if (blanks > 10) assert.ok(no, n); assert.equal(await a.locator("#report [data-anyway]").count(), no ? 1 : 0); if (n === "Xyris") { assert.equal(await a.inputValue("#tierof"), "4", "the owner's word"); assert.equal(no, ""); assert.match(t, /likely better than its results/); } await a.fill("#list", ""); await says(a, /cards work here/); }
assert.equal((await a.request.get(base + "LICENSE")).status(), 200); assert.match(await report(a), /GPL-3\.0/);
await a.fill("#list", "Commander\n1 Hazel of the Rootbloom\n\nDeck\n1 Sol Rign\n1 Lightning Bolt\n1 Black Lotus\n2 Skullclamp\n60 Forest"); await says(a, /Outside the commander/);
{ const t = await report(a); for (const x of [/66 cards: 34 are missing|67 cards|65 cards: 35 are missing/, /“Sol Rign”/, /Lightning Bolt/, /Banned in Commander: Black Lotus/, /More than one copy of Skullclamp/]) assert.match(t, x); } await shot(a, "wrong-list", true);
await a.click('[data-is="Sol Ring"]'); await a.waitForFunction(() => /1 Sol Ring\n/.test(document.querySelector("#list").value) && !/Sol Rign/.test(document.querySelector("#report").innerText));
await a.fill("#list", "1 Sol Ring\n99 Forest"); await says(a, /No commander/); assert.ok(await a.locator("#save").isDisabled());

// words of the language, a file in one line, names that are too long, a hundred that nobody knows, too few cards, a table
await a.fill("#list", "Commander\n1 Hazel of the Rootbloom\n\nDeck\n99 Forest\n1 constructor"); await says(a, /“constructor”/);
await a.fill("#list", `Commander\n1 Hazel of the Rootbloom\n\nDeck\n1 ${"Verylongcardnamewithoutanyspace".repeat(12)}\n${"x".repeat(3000)}\n98 Forest`); await says(a, /Verylong/); await fits(a, "a long name");
{ const ms = await a.evaluate(async () => { const b = document.querySelector("#list"); let worst = 0, last = performance.now(), on = true; const tick = () => { const n = performance.now(); worst = Math.max(worst, n - last); last = n; if (on) setTimeout(tick, 5); }; tick(); b.value = `Commander\n1 Hazel of the Rootbloom\n\nDeck\n${Array.from({ length: 300 }, (_, i) => `1 Unbekannte Karte ${String.fromCharCode(97 + i % 26)}${i} des Waldes`).join("\n")}`; b.dispatchEvent(new Event("input", { bubbles: true })); while (!/300 names/.test(document.querySelector("#report").innerText)) await new Promise((r) => setTimeout(r, 20)); on = false; return Math.round(worst); }); console.log(`300 unknown names hold the page up for ${ms} ms`); if (ms > 2000) bad.push(`300 unknown names: ${ms} ms`); }
await a.fill("#list", "1 Hazel of the Rootbloom"); await says(a, /at least 40 cards/); assert.ok(await a.locator("#save").isDisabled());
await a.setInputFiles("#listfile", { name: "deck.csv", mimeType: "text/csv", buffer: Buffer.from('"Count","Tradelist Count","Name","Edition"\n"1","0","Hazel of the Rootbloom","blc"\n"99","0","Forest","blb"\n') }); await says(a, /The list is in order/);
// a combo that the owner of another deck means is only asked about
await a.fill("#list", "Commander\n1 The Ur-Dragon\n\nDeck\n1 Repercussion\n1 Blasphemous Act\n97 Mountain"); await says(a, /Bracket 4 if meant as a combo/); assert.match(await report(a), /The rules allow any/);

// a whole deck, saved
await a.fill("#list", LIST); await says(a, /Hazel of the Rootbloom, 100 cards/); await says(a, /The list is in order/); await says(a, /as blanks/); await a.fill("#deckname", "Nuts <b>& bolts</b>"); assert.match(await report(a), /No win rate .*its commander \(Hazel of the Rootbloom\) doesn’t work here yet, and neither do \d+ other cards/); await shot(a, "report", true);
await a.click("#report [data-anyway]"); await says(a, /show its win rate all the same/); assert.match(await report(a), /likely better than its results/); assert.equal(await a.locator("#report [data-anyway]").count(), 0); await a.reload(); await ready(a);   // (asked for in this visit only)
await a.click("#roster [data-add]"); await a.fill("#list", LIST); await says(a, /No win rate/); await a.fill("#deckname", "Nuts <b>& bolts</b>");
await a.click("#save"); await a.waitForFunction(() => /Nuts <b>/.test(document.querySelector("#decklist h1")?.textContent ?? ""), null, { timeout: 120000 }); assert.match(await a.locator("#decklist .why").innerText(), /its commander \(Hazel/); await shot(a, "deck");
const kept = await a.evaluate(() => JSON.parse(localStorage.getItem("podsim.decks"))); assert.equal(kept.length, 1);
if (a.asked.some((u) => !u.startsWith(base) && !/^https:\/\/(cards|api)\.scryfall\.(io|com)\//.test(u) && !u.startsWith("data:") && !u.startsWith("blob:"))) bad.push(`outside requests: ${a.asked.filter((u) => !u.startsWith(base) && !/scryfall|^data:/.test(u)).slice(0, 3)}`);

// its odds: none until somebody asks for them; then precons, playgroup and bracket next to each other
await a.click('#decklist [data-do="odds"]'); assert.ok(await a.locator("#fields").isHidden()); assert.match(await a.locator("#fieldnote").innerText(), /No win rate, because it would mislead: its commander \(Hazel/); await a.locator("#one").scrollIntoViewIfNeeded(); await shot(a, "fields-none");
await a.click("#fieldnote [data-anyway]"); assert.ok(await a.locator("#fields").isVisible()); await a.selectOption("#games", "500");
for (const f of ["precon", "playgroup", "tier", "any"]) { await a.click(`[data-field="${f}"]`); await a.waitForFunction(() => !document.querySelector("#run").disabled, null, { timeout: 900000 }); }
{ const t = await a.locator("#fields").innerText(); assert.equal(t.match(/500 games against three of/g)?.length, 4, t); assert.equal(t.match(/±/g).length, 4); assert.match(await a.locator("#fieldnote").innerText(), /\d+ of Hazel’s 100 cards.*don’t work here yet/); console.log(t.replace(/\n+/g, " ")); }
await a.locator("#one").scrollIntoViewIfNeeded(); await shot(a, "fields");
// for a deck of the page as well
await a.click("#fielddeck button"); await a.click('.picks [data-s="sai"]'); await a.click('[data-field="precon"]'); await a.waitForFunction(() => /500 games/.test(document.querySelector("#fields").innerText) && !document.querySelector("#run").disabled, null, { timeout: 900000 }); assert.ok(await a.locator("#fieldnote").isHidden());

// it is still there after a reload; a game with it, watched; its link in another browser
await a.reload(); await ready(a); assert.equal(await a.locator("#roster .tiers:last-child [data-s]").count(), 1);
await a.click("#roster .tiers:last-child [data-s]"); { // the seat has a reason in the place of the percentage and of the stake; the others have theirs, and a word about them
  const seat = a.locator("#seats .mine"), text = () => seat.innerText(), holes = () => a.locator("#lobby .holes").innerText(); await a.waitForFunction(() => /400 quick games/.test(document.querySelector("#oddsnote").textContent), null, { timeout: 1200000 });
  assert.match(await text(), /No win rate/); assert.doesNotMatch(await text(), /%|to win|Back it/); assert.equal(await a.locator("#seats .odds").count(), 3); assert.equal(await a.locator("#seats [data-back]").count(), 3); assert.match(await holes(), /^The other decks’ numbers are off too.*Hazel/); await shot(a, "lobby-with-it", true);
  const none = (box) => a.locator(`${box} .bar`).evaluateAll((l) => l.map((x) => [/Hazel/.test(x.innerText), !!x.querySelector("output"), !!x.querySelector(".why")]));
  const run = async (what) => { await a.evaluate(() => document.querySelector("#oddsout").replaceChildren()); await a.click(what); await a.waitForFunction(() => +(document.querySelector("#oddsout .dim")?.textContent.match(/([\d,]+) of/)?.[1] ?? 0) > 40, null, { timeout: 900000 }); await a.click("#halt").catch(() => {}); await a.waitForFunction(() => !document.querySelector("#run").disabled); };
  await a.click("#tab-odds"); await a.click("#halt").catch(() => {}); await a.selectOption("#games", "500"); await run("#run"); let l = await none("#oddsout"); assert.equal(l.length, 4); for (const [hers, number, why] of l) assert.deepEqual([number, why], [!hers, hers]); assert.match(await a.locator("#oddsout .note").innerText(), /^The other decks’ numbers are off too/); assert.doesNotMatch(await a.locator("#oddstitle").innerText(), /Hazel wins/); await shot(a, "pod-none", true);
  await a.selectOption("#tier", "2"); await run("#every"); l = await none("#oddsout"); assert.equal(l.filter((x) => x[0]).length, 1); for (const [hers, number, why] of l) assert.deepEqual([number, why], [!hers, hers]); await shot(a, "ranking-none", true);
  await a.click("#oddsout [data-anyway]"); assert.ok((await none("#oddsout")).every((x) => x[1] && !x[2])); assert.match(await a.locator("#oddsout .note").innerText(), /of Hazel’s 100 cards, its commander among them, don’t work here yet.*The other decks’ numbers/);
  await a.click("#tab-table"); assert.match(await text(), /to win/); assert.match(await text(), /Back it/); assert.match(await holes(), /of Hazel’s 100 cards/);
}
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

// nothing that is stored is ever lost: two tabs, a library that doesn't load, an entry that nobody can read
{
  const kept = (p) => p.evaluate(() => JSON.parse(localStorage.getItem("podsim.decks") || "[]").map((d) => d.name)), names = (p, box) => p.locator(`${box} .tiers:last-child [data-s]`).allInnerTexts().then((l) => l.map((x) => x.replace(/\s+\d$/, "").trim()).sort());
  const add = async (p, name, swap = "1 Sol Ring") => { await p.click("#tab-decks"); await p.click("#deckpick [data-add]"); await p.fill("#list", LIST.replace("1 Sol Ring", swap)); await says(p, /cards work/); await p.fill("#deckname", name); await p.click("#save"); await p.waitForFunction((n) => document.querySelector("#decklist h1")?.textContent === n && !document.querySelector("#decks").hidden, name, { timeout: 120000 }); };
  const waits = (p, n) => p.waitForFunction((n) => document.querySelectorAll("#roster .tiers:last-child [data-s]").length === n, n, { timeout: 120000 });
  const one = await visitor(); await one.goto(base); await ready(one); const two = await visitor(one.context()); await two.goto(base); await ready(two);
  await add(one, "Old list"); await waits(two, 1);   // (the other tab sees it come)
  await add(two, "New list", "1 Mind Stone"); assert.deepEqual(await kept(two), ["Old list", "New list"]);
  await one.waitForFunction(() => document.querySelectorAll("#deckpick .tiers:last-child [data-s]").length === 2, null, { timeout: 120000 });
  for (const p of [one, two]) assert.deepEqual(await names(p, "#deckpick"), ["New list", "Old list"], "two decks with one commander go by their names");
  await shot(two, "two-versions");
  // the odds name them apart
  await two.click("#tab-table"); await waits(two, 2); await two.locator("#roster .tiers:last-child [data-s]").first().click(); await two.locator("#seats [data-swap]").first().click(); await two.locator("#dlg [data-s^=my]").last().click(); await two.click("#tab-odds"); assert.deepEqual((await two.locator("#oddspod").innerText()).match(/(New|Old) list/g).sort(), ["New list", "Old list"]);
  await one.evaluate(() => { const l = JSON.parse(localStorage.getItem("podsim.decks")); localStorage.setItem("podsim.decks", JSON.stringify([{ name: "From tomorrow", commander: "Nobody Knows Her", partner: null, cards: { Forest: 99 }, bracket: 2 }, ...l])); });
  down = true; const three = await visitor(one.context()); await three.goto(base); await ready(three); assert.deepEqual(await names(three, "#roster"), []); assert.match(await three.locator("#toast").innerText(), /didn’t load/); down = false;
  await add(three, "After the failure", "1 Thought Vessel"); assert.deepEqual(await kept(three), ["From tomorrow", "Old list", "New list", "After the failure"]);
  assert.deepEqual(await names(three, "#deckpick"), ["After the failure", "New list", "Old list"], "the kept decks come back with the library");
  // deleted in one tab: gone in the store, a guest in the others; changed in the store's own place
  await three.click('[data-do="remove"]'); await three.waitForFunction(() => JSON.parse(localStorage.getItem("podsim.decks")).length === 3, null, { timeout: 60000 }); assert.deepEqual(await kept(three), ["From tomorrow", "Old list", "New list"]);
  await one.click("#tab-decks"); await one.locator("#deckpick .tiers:last-child [data-s]", { hasText: "Old list" }).click(); await one.click('[data-do="edit"]'); await one.waitForFunction(() => !document.querySelector("#save").disabled); await one.fill("#deckname", "Older list"); await one.click("#save"); await one.waitForFunction(() => document.querySelector("#decklist h1")?.textContent === "Older list", null, { timeout: 120000 });
  assert.deepEqual(await kept(one), ["From tomorrow", "Older list", "New list"]); await one.context().close();
}
// a deck with few blanks, its commander not among them: a win rate with a remark, as ever
{
  const x = await visitor(); await x.goto(base); await ready(x); await x.click("#roster [data-add]"); await says(x, /cards work here/); await x.click('[data-list="4"]'); await says(x, /The list is in order/); await shot(x, "xyris", true);
  await x.click("#save"); await x.waitForFunction(() => /Xyris/.test(document.querySelector("#decklist h1")?.textContent ?? "") && !document.querySelector("#decks").hidden, null, { timeout: 120000 }); assert.equal(await x.locator(".why").count(), 0);
  await x.click('#decklist [data-do="odds"]'); await x.selectOption("#games", "500"); await x.click('[data-field="tier"]'); await x.waitForFunction(() => /\d\d+ games against/.test(document.querySelector("#fields").innerText), null, { timeout: 900000 }); if (!shots) await x.click("#fields [data-halt]").catch(() => {}); await x.waitForFunction(() => !document.querySelector("#run").disabled, null, { timeout: 1200000 });
  assert.match(await x.locator("#fields").innerText(), /%/); assert.match(await x.locator("#fieldnote").innerText(), /^\d+ of Xyris’s 100 cards don’t work here yet: the deck is likely better than its result\.$/); assert.equal(await x.inputValue("#ftier"), "4"); await x.locator("#one").scrollIntoViewIfNeeded(); await shot(x, "xyris-fields"); await x.context().close();
}
// old links go on working
const d = await visitor(); await d.goto(`${base}#pod=sai,wort,brago,giada&seed=5`); await d.waitForFunction(() => document.querySelectorAll("#log li").length > 3, null, { timeout: 120000 }); assert.ok(!d.asked.some((u) => /library\//.test(u)));
await browser.close(); server.close();
console.log(bad.length ? [...new Set(bad)].join("\n") : `adding a deck${phone ? " on a phone" : ""}: all well`); process.exit(bad.length ? 1 : 0);
