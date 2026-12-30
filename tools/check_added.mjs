// node tools/check_added.mjs [--dir site] [--phone] [--shots DIR]: adding a deck on the built page, as a person does it (Playwright with Chromium).
import http from "node:http"; import fs from "node:fs"; import path from "node:path"; import { createRequire } from "node:module"; import assert from "node:assert/strict";
const { chromium } = createRequire(import.meta.url)("playwright");
const arg = (k, d) => { const i = process.argv.indexOf(`--${k}`); return i < 0 ? d : process.argv[i + 1]; }, phone = process.argv.includes("--phone"), shots = arg("shots", null);
const dir = path.resolve(arg("dir", "site")), type = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
let down = false;   // the library, for a while
const server = http.createServer((q, r) => { if (down && /library\//.test(q.url)) return r.writeHead(503).end(); const f = path.join(dir, decodeURIComponent(new URL(q.url, "http://x").pathname).replace(/\/$/, "/index.html")); if (!f.startsWith(dir) || !fs.existsSync(f)) return r.writeHead(404).end(); r.writeHead(200, { "content-type": type[path.extname(f)] ?? "text/plain" }); fs.createReadStream(f).pipe(r); }).listen(0);
await new Promise((ok) => server.on("listening", ok));
const base = `http://localhost:${server.address().port}/`, browser = await chromium.launch(), LIST = fs.readFileSync("tools/added_deck.txt", "utf8"), bad = [];
// a list with two cards that don't work yet, its commander not among them, and its owner's bracket
const FEW = fs.readFileSync("data/lists/1-first-flight.txt", "utf8").replace("Name = First Flight\n", "Name = Flock\nBracket = 4\n").replace("1 Gideon Jura", "1 Serra Angel").replace("1 Ever-Watching Threshold", "1 Sun Titan");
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
for (const [i, n] of (await a.locator("[data-list]").allInnerTexts()).entries()) { await a.click(`[data-list="${i}"]`); await says(a, /The list is in order/); assert.equal(await a.locator("#deckname").getAttribute("placeholder"), n); const t = await report(a), no = /No win rate for this deck, because it would mislead: (.*?)\. You can/.exec(t)?.[1] ?? ""; console.log(`${n}: ${t.match(/\d+ of 100 cards work/)[0]}; ${no ? `no win rate, ${no}` : "a win rate"}`); const blanks = +t.match(/(\d+) don’t work yet/)[1]; if (blanks > 15) assert.ok(no, n); assert.equal(await a.locator("#report [data-anyway]").count(), no ? 1 : 0); await a.fill("#list", ""); await says(a, /cards work here/); }
await a.fill("#list", FEW); await says(a, /The list is in order/); { const t = await report(a); assert.equal(await a.inputValue("#tierof"), "4", "the owner's word"); assert.doesNotMatch(t, /No win rate/); assert.match(t, /can put its win rate off by about 2 points, on top of chance/); } await a.fill("#list", ""); await says(a, /cards work here/);
assert.equal((await a.request.get(base + "LICENSE")).status(), 200); assert.match(await report(a), /GPL-3\.0/);
await a.fill("#list", "Commander\n1 Thelon of Havenwood\n\nDeck\n1 Sol Rign\n1 Lightning Bolt\n1 Black Lotus\n2 Skullclamp\n60 Forest"); await says(a, /Outside the commander/);
{ const t = await report(a); for (const x of [/66 cards: 34 are missing|67 cards|65 cards: 35 are missing/, /“Sol Rign”/, /Lightning Bolt/, /Banned in Commander: Black Lotus/, /More than one copy of Skullclamp/]) assert.match(t, x); } await shot(a, "wrong-list", true);
await a.click('[data-is="Sol Ring"]'); await a.waitForFunction(() => /1 Sol Ring\n/.test(document.querySelector("#list").value) && !/Sol Rign/.test(document.querySelector("#report").innerText));
await a.fill("#list", "1 Sol Ring\n99 Forest"); await says(a, /No commander/); assert.ok(await a.locator("#save").isDisabled());

// words of the language, a file in one line, names that are too long, a hundred that nobody knows, too few cards, a table
await a.fill("#list", "Commander\n1 Thelon of Havenwood\n\nDeck\n99 Forest\n1 constructor"); await says(a, /“constructor”/);
await a.fill("#list", `Commander\n1 Thelon of Havenwood\n\nDeck\n1 ${"Verylongcardnamewithoutanyspace".repeat(12)}\n${"x".repeat(3000)}\n98 Forest`); await says(a, /Verylong/); await fits(a, "a long name");
{ const ms = await a.evaluate(async () => { const b = document.querySelector("#list"); let worst = 0, last = performance.now(), on = true; const tick = () => { const n = performance.now(); worst = Math.max(worst, n - last); last = n; if (on) setTimeout(tick, 5); }; tick(); b.value = `Commander\n1 Thelon of Havenwood\n\nDeck\n${Array.from({ length: 300 }, (_, i) => `1 Unbekannte Karte ${String.fromCharCode(97 + i % 26)}${i} des Waldes`).join("\n")}`; b.dispatchEvent(new Event("input", { bubbles: true })); while (!/300 names/.test(document.querySelector("#report").innerText)) await new Promise((r) => setTimeout(r, 20)); on = false; return Math.round(worst); }); console.log(`300 unknown names hold the page up for ${ms} ms`); if (ms > 2000) bad.push(`300 unknown names: ${ms} ms`); }
await a.fill("#list", "1 Thelon of Havenwood"); await says(a, /at least 40 cards/); assert.ok(await a.locator("#save").isDisabled());
await a.setInputFiles("#listfile", { name: "deck.csv", mimeType: "text/csv", buffer: Buffer.from('"Count","Tradelist Count","Name","Edition"\n"1","0","Thelon of Havenwood","c15"\n"99","0","Forest","blb"\n') }); await says(a, /The list is in order/);
// a combo that the owner of another deck means is only asked about
await a.fill("#list", "Commander\n1 The Ur-Dragon\n\nDeck\n1 Repercussion\n1 Blasphemous Act\n97 Mountain"); await says(a, /Bracket 4 if meant as a combo/); assert.match(await report(a), /The rules allow any/);

// a whole deck, saved
await a.fill("#list", LIST); await says(a, /Thelon of Havenwood, 100 cards/); await says(a, /The list is in order/); await says(a, /don’t work yet/); await a.fill("#deckname", "Bones <b>& dust</b>"); assert.match(await report(a), /No win rate .*its commander \(Thelon of Havenwood\) doesn’t work here yet, and neither do \d+ other cards/); await shot(a, "report", true);
await a.click("#report [data-anyway]"); await says(a, /show its win rate all the same/); assert.match(await report(a), /likely better than its result/); assert.equal(await a.locator("#report [data-anyway]").count(), 0); await a.reload(); await ready(a);   // (asked for in this visit only)
await a.click("#roster [data-add]"); await a.fill("#list", LIST); await says(a, /No win rate/); await a.fill("#deckname", "Bones <b>& dust</b>");
await a.click("#save"); await a.waitForFunction(() => /Bones <b>/.test(document.querySelector("#decklist h1")?.textContent ?? ""), null, { timeout: 120000 }); assert.match(await a.locator("#decklist .why").innerText(), /its commander \(Thelon/); await shot(a, "deck");
const kept = await a.evaluate(() => JSON.parse(localStorage.getItem("podsim.decks"))); assert.equal(kept.length, 1);
if (a.asked.some((u) => !u.startsWith(base) && !/^https:\/\/(cards|api)\.scryfall\.(io|com)\//.test(u) && !u.startsWith("data:") && !u.startsWith("blob:"))) bad.push(`outside requests: ${a.asked.filter((u) => !u.startsWith(base) && !/scryfall|^data:/.test(u)).slice(0, 3)}`);

// its odds: none until somebody asks for them; then precons, playgroup and bracket next to each other
await a.click('#decklist [data-do="odds"]'); assert.ok(await a.locator("#fields").isHidden()); assert.match(await a.locator("#fieldnote").innerText(), /No win rate, because it would mislead: its commander \(Thelon/); await a.locator("#one").scrollIntoViewIfNeeded(); await shot(a, "fields-none");
await a.click("#fieldnote [data-anyway]"); assert.ok(await a.locator("#fields").isVisible()); await a.selectOption("#games", "500");
for (const f of ["precon", "playgroup", "tier", "any"]) { await a.click(`[data-field="${f}"]`); await a.waitForFunction(() => !document.querySelector("#run").disabled, null, { timeout: 900000 }); }
{ const t = await a.locator("#fields").innerText(); assert.equal(t.match(/500 games against three of/g)?.length, 4, t); assert.equal(t.match(/% ±/g).length, 4); assert.equal(t.match(/how far the \d+ missing cards(?: and the \d+ cards? without a line)? put it off isn’t known/g).length, 4); assert.match(await a.locator("#fieldnote").innerText(), /\d+ of Thelon’s 100 cards.*don’t work here yet/); console.log(t.replace(/\n+/g, " ")); }
await a.locator("#one").scrollIntoViewIfNeeded(); await shot(a, "fields");
// for a deck of the page as well
await a.click("#fielddeck button"); await a.click('.picks [data-s="sai"]'); await a.click('[data-field="precon"]'); await a.waitForFunction(() => /500 games/.test(document.querySelector("#fields").innerText) && !document.querySelector("#run").disabled, null, { timeout: 900000 }); assert.ok(await a.locator("#fieldnote").isHidden());

// it is still there after a reload; a game with it, watched; its link in another browser
await a.reload(); await ready(a); assert.equal(await a.locator("#roster .tiers:last-child [data-s]").count(), 1);
await a.click("#roster .tiers:last-child [data-s]"); { // the seat has a reason in the place of the percentage and of the stake; the others have theirs, and a word about them
  const seat = a.locator("#seats .mine"), text = () => seat.innerText(), holes = () => a.locator("#lobby .holes").innerText(); await a.waitForFunction(() => /400 quick games/.test(document.querySelector("#oddsnote").textContent), null, { timeout: 1200000 });
  assert.match(await text(), /No win rate/); assert.doesNotMatch(await text(), /%|to win|Back it/); assert.equal(await a.locator("#seats .odds").count(), 3); assert.equal(await a.locator("#seats [data-back]").count(), 3); assert.match(await holes(), /^The other decks’ numbers are off too.*Thelon/); await shot(a, "lobby-with-it", true);
  const none = (box) => a.locator(`${box} .bar`).evaluateAll((l) => l.map((x) => [/Thelon/.test(x.innerText), !!x.querySelector("output"), !!x.querySelector(".why")]));
  const run = async (what) => { await a.evaluate(() => document.querySelector("#oddsout").replaceChildren()); await a.click(what); await a.waitForFunction(() => +(document.querySelector("#oddsout .dim")?.textContent.match(/([\d,]+) of/)?.[1] ?? 0) > 40, null, { timeout: 900000 }); await a.click("#halt").catch(() => {}); await a.waitForFunction(() => !document.querySelector("#run").disabled); };
  await a.click("#tab-odds"); await a.click("#halt").catch(() => {}); await a.selectOption("#games", "500"); await run("#run"); let l = await none("#oddsout"); assert.equal(l.length, 4); for (const [hers, number, why] of l) assert.deepEqual([number, why], [!hers, hers]); assert.match(await a.locator("#oddsout .note").innerText(), /^The other decks’ numbers are off too/); assert.doesNotMatch(await a.locator("#oddstitle").innerText(), /Thelon wins/); await shot(a, "pod-none", true);
  await a.selectOption("#tier", "2"); await run("#every"); l = await none("#oddsout"); assert.equal(l.filter((x) => x[0]).length, 1); for (const [hers, number, why] of l) assert.deepEqual([number, why], [!hers, hers]); await shot(a, "ranking-none", true);
  await a.click("#oddsout [data-anyway]"); assert.ok((await none("#oddsout")).every((x) => x[1] && !x[2])); assert.match(await a.locator("#oddsout .note").innerText(), /of Thelon’s 100 cards, its commander among them, don’t work here yet.*The other decks’ numbers/);
  await a.click("#tab-table"); assert.match(await text(), /to win/); assert.match(await text(), /Back it/); assert.match(await holes(), /of Thelon’s 100 cards/);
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
assert.equal(await c.locator("#deckname").inputValue(), "Bones <b>& dust</b>"); assert.match(await report(c), /The list is in order/);
await c.goto(base + "#deck=nonsense"); await ready(c);   // (the page loads itself again for a deck's link)

// changed, then deleted
await a.click('[data-do="edit"]'); await a.waitForFunction(() => !document.querySelector("#save").disabled); await a.fill("#deckname", "Graves"); await a.fill("#list", (await a.inputValue("#list")).replace("1 Sol Ring", "1 Forest")); await a.waitForTimeout(400);
await a.click("#save"); await a.waitForFunction(() => document.querySelector("#decklist h1")?.textContent === "Graves" && !document.querySelector("#decks").hidden, null, { timeout: 120000 });
{ const l = await a.evaluate(() => JSON.parse(localStorage.getItem("podsim.decks"))); assert.deepEqual(l.map((d) => [d.name, d.cards["Sol Ring"]]), [["Graves", undefined]]); }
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
  await add(three, "After the failure", "1 Fellwar Stone"); assert.deepEqual(await kept(three), ["From tomorrow", "Old list", "New list", "After the failure"]);
  assert.deepEqual(await names(three, "#deckpick"), ["After the failure", "New list", "Old list"], "the kept decks come back with the library");
  // deleted in one tab: gone in the store, a guest in the others; changed in the store's own place
  await three.click('[data-do="remove"]'); await three.waitForFunction(() => JSON.parse(localStorage.getItem("podsim.decks")).length === 3, null, { timeout: 60000 }); assert.deepEqual(await kept(three), ["From tomorrow", "Old list", "New list"]);
  await one.click("#tab-decks"); await one.locator("#deckpick .tiers:last-child [data-s]", { hasText: "Old list" }).click(); await one.click('[data-do="edit"]'); await one.waitForFunction(() => !document.querySelector("#save").disabled); await one.fill("#deckname", "Older list"); await one.click("#save"); await one.waitForFunction(() => document.querySelector("#decklist h1")?.textContent === "Older list", null, { timeout: 120000 });
  assert.deepEqual(await kept(one), ["From tomorrow", "Older list", "New list"]); await one.context().close();
}
// a deck with few blanks, its commander not among them: a win rate with a remark, as ever
{
  const x = await visitor(); await x.goto(base); await ready(x); await x.click("#roster [data-add]"); await says(x, /cards work here/); await x.fill("#list", FEW); await says(x, /The list is in order/); await shot(x, "few", true);
  await x.click("#save"); await x.waitForFunction(() => /Flock/.test(document.querySelector("#decklist h1")?.textContent ?? "") && !document.querySelector("#decks").hidden, null, { timeout: 120000 }); assert.equal(await x.locator(".why").count(), 0);
  await x.click('#decklist [data-do="odds"]'); await x.selectOption("#games", "500"); await x.click('[data-field="tier"]'); await x.waitForFunction(() => /\d\d+ games against/.test(document.querySelector("#fields").innerText), null, { timeout: 900000 }); if (!shots) await x.click("#fields [data-halt]").catch(() => {}); await x.waitForFunction(() => !document.querySelector("#run").disabled, null, { timeout: 1200000 });
  assert.match(await x.locator("#fields").innerText(), /% ±.*±\d+\.\d for chance, ±2\.1 for 2 stand-ins/s); assert.match(await x.locator("#fieldnote").innerText(), /^2 of Isperia’s 100 cards don’t work here yet; cyclers take their place\. That can put its win rate off by about 2 points, on top of chance\.$/); assert.equal(await x.inputValue("#ftier"), "4"); await x.locator("#one").scrollIntoViewIfNeeded(); await shot(x, "few-fields"); await x.context().close();
}
// what takes the place of missing cards: a choice in the form and on the deck's page, kept, sent along, and clear at the table
{
  const x = await visitor(); await x.goto(base); await ready(x); const F = "#report .fill", kept = () => x.evaluate(() => JSON.parse(localStorage.getItem("podsim.decks"))), of = (box) => x.locator(`${box} input:checked`).inputValue();
  const XY = FEW;
  await x.click("#roster [data-add]"); await x.fill("#list", "Commander\n1 Sai, Master Thopterist\n\nDeck\n99 Island"); await says(x, /100 of 100 cards work/); assert.equal(await x.locator(F).count(), 0, "nothing is missing: nothing to choose"); assert.equal(await x.locator("#report .wish").count(), 0, "nothing to ask for"); assert.match(await report(x), /0 missing/);
  await x.fill("#list", "Commander\n1 Thelon of Havenwood\n\nDeck\n99 Forest"); await says(x, /99 of 100 cards work/); assert.equal(await x.locator(F).count(), 0, "a commander is never filled");
  await x.fill("#list", XY.replace("1 Sol Ring", "1 Ghost Town")); await says(x, /97 of 100 cards work/); assert.equal(await of(F), "mix"); assert.match(await report(x), /In place of the 3 missing cards/); assert.match(await report(x), /The missing cards can put its win rate off by about 3 points/); { const t = await report(x); assert.match(t, /Ghost Town → (Plains|Island)/); assert.match(t, /Thunderclap Wyvern → Cycler: /); } await shot(x, "switch-mix", true);
  // asking for the missing cards: a new tab at GitHub with their names, and nothing else of the deck
  { const w = x.locator("#report .wish a"); assert.equal(await w.count(), 1); assert.equal(await w.innerText(), "Ask for these cards"); assert.equal(await w.getAttribute("target"), "_blank"); assert.match(await w.getAttribute("rel"), /noopener noreferrer/);
    const u = new URL(await w.getAttribute("href")), t = `${u.searchParams.get("title")}\n${u.searchParams.get("body")}`; assert.equal(u.origin + u.pathname, "https://github.com/JeppeHagedorn/edh-pod-sim/issues/new"); assert.match(t, /- Ghost Town\n/); assert.match(t, /- Thunderclap Wyvern\n/); assert.equal(t.match(/^- /gm).length, 3 + (await report(x)).match(/(\d+) but for a line/)[1] * 1); assert.doesNotMatch(t, /Island|Plains|Isperia/);
    const box = await w.boundingBox(); assert.ok(box.height >= 44, `${box.height}`); await w.scrollIntoViewIfNeeded(); await shot(x, "ask");
    await x.context().route("https://github.com/**", (r) => r.fulfill({ body: "github" })); const [tab] = await Promise.all([x.context().waitForEvent("page"), w.click()]); await tab.waitForLoadState(); assert.match(tab.url(), /^https:\/\/github\.com\/JeppeHagedorn\/edh-pod-sim\/issues\/new\?title=Cards/); assert.equal(await tab.evaluate(() => [document.referrer, window.opener].join()), ","); await tab.close(); }
  await x.click(`${F} [value=blanks]`); await says(x, /3 as blanks/); assert.match(await report(x), /about 1 point too low, give or take 3/); assert.doesNotMatch(await report(x), /→/); await shot(x, "switch-blanks", true);
  await x.click(`${F} [value=cyclers]`); await says(x, /Ghost Town → Cycler/); assert.equal(await x.evaluate(() => document.activeElement.value), "cyclers", "the choice keeps the focus"); await shot(x, "switch-cyclers", true);
  // up to 15 with stand-ins, up to 10 as blanks; more, and there is a notice; names that nobody knows count
  const n = (k) => XY.split("\n").map((l) => /^1 (?!Isperia|Tide Skimmer|Thunderclap)/.test(l) && k-- > 0 ? `1 Unbekannt ${String.fromCharCode(97 + k)}` : l).join("\n");
  await x.fill("#list", n(13)); await says(x, /85 of 100 cards work/); assert.doesNotMatch(await report(x), /No win rate/); assert.match(await report(x), /Cyclers stand in for them/); await x.click(`${F} [value=blanks]`); await says(x, /No win rate/); assert.match(await report(x), /15 of its 100 cards don’t work here yet, too many to leave them blank\./); await x.click(`${F} [value=mix]`); await says(x, /→/); assert.doesNotMatch(await report(x), /No win rate/);
  await x.fill("#list", n(14)); await says(x, /No win rate/);
  // saved with the choice; another choice on its page is another deck in its place
  await x.fill("#list", n(6)); await says(x, /92 of 100 cards work/); await x.click(`${F} [value=cyclers]`); await says(x, /→ Cycler/); await x.click("#save"); const D = "#decklist .fill", at = (v) => x.waitForFunction((v) => document.querySelector("#decklist .fill :checked:not(:disabled)")?.value === v, v, { timeout: 120000 }); await at("cyclers");
  assert.deepEqual((await kept()).map((d) => [d.fill, d.cards["Unbekannt a"]]), [["cyclers", 1]]); assert.match(await x.locator("#decklist").innerText(), /8 of Isperia’s 100 cards don’t work here yet; cyclers take their place/); assert.match(await x.locator("#decklist").innerText(), /Stand-ins \(8\)/); await shot(x, "deck-cyclers", true);
  { const top = () => x.evaluate(() => [Math.round(document.querySelector("#decklist h1").getBoundingClientRect().top), Math.round(document.querySelector("#decklist .fill").getBoundingClientRect().top)]), [head] = await top(); assert.ok(head > 0 && head < view.viewport.height, `the new deck is out of sight: ${head}`);
    await x.locator(`${D} [value=blanks]`).scrollIntoViewIfNeeded(); const y = (await top())[1]; await x.click(`${D} [value=blanks]`); await at("blanks"); await x.waitForTimeout(100); assert.ok(Math.abs((await top())[1] - y) < 3, "the switch runs away from the finger"); } assert.deepEqual((await kept()).map((d) => d.fill), ["blanks"]); assert.doesNotMatch(await x.locator("#decklist").innerText(), /Stand-ins/);
  const linked = async () => x.evaluate(async () => { let u; navigator.clipboard.writeText = async (x) => { u = x; }; document.querySelector('[data-do="link"]').click(); for (let i = 0; i < 100 && !u; i++) await new Promise((r) => setTimeout(r, 50)); return u; }), blankLink = await linked();
  // no old number stands beside the new deck
  await x.click("#tab-table"); assert.match(await x.locator("#seats").innerText(), /to win/); assert.doesNotMatch(await x.locator("#oddsnote").innerText(), /^Odds from 400/); await x.click("#tab-decks");
  await x.click(`${D} [value=mix]`); await at("mix"); assert.deepEqual((await kept()).map((d) => [d.fill, d.cards["Unbekannt a"]]), [[undefined, 1]]); const mixLink = await linked(); console.log(`a link with the default has ${mixLink.length} characters, with another choice ${blankLink.length}`); if (blankLink.length > mixLink.length + 16) bad.push("the choice makes the link long");
  for (const [u, v] of [[blankLink, "blanks"], [mixLink, "mix"]]) { const y = await visitor(); await y.goto(u); await y.waitForFunction(() => !document.querySelector("#add").hidden && !document.querySelector("#save").disabled, null, { timeout: 120000 }); assert.equal(await y.locator(`${F} :checked`).inputValue(), v); assert.match(await report(y), /92 of 100/); await y.context().close(); }
  // its number in the lobby, and next to the others in Odds
  await x.click('#decklist [data-do="play"]'); await x.waitForFunction(() => /400 quick games/.test(document.querySelector("#oddsnote").textContent) && /%/.test(document.querySelector("#seats .mine .odds").textContent), null, { timeout: 1200000 }); assert.match(await x.locator("#seats .mine").innerText(), /\d+% to win, ±\d+/); assert.equal(await x.locator("#seats .odds", { hasText: "±" }).count(), 1); assert.match(await x.locator("#lobby .holes").innerText(), /off by about 4 points, on top of chance/); await shot(x, "lobby-margin", true);
  await x.click("#tab-odds"); await x.click("#halt").catch(() => {}); await x.selectOption("#games", "500"); await x.click("#run"); await x.waitForFunction(() => /500 of 500/.test(document.querySelector("#oddsout .dim")?.textContent ?? ""), null, { timeout: 900000 }); assert.equal(await x.locator("#oddsout .off").count(), 1); assert.match(await x.locator("#oddsout .off").innerText(), /^±\d\.\d for chance, ±4\.2 for 8 stand-ins$/); await shot(x, "odds-margin", true);
  // in its seat: a stand-in in hand says what it is, and a person can cycle it or play it
  // (a list with ten of a land that doesn't work, so that one comes soon)
  await x.click("#tab-decks"); await x.click("#deckpick [data-add]"); await x.fill("#list", XY.replace("1 Sol Ring", "10 Ghost Town").replace("1 Port Town", "10 Thunderclap Wyvern")); await says(x, /22 of its 118 cards/); await x.click("#save"); await x.waitForFunction(() => /10 copies/.test(document.querySelector("#decklist").innerText) && document.querySelector("#decklist .fill :checked:not(:disabled)"), null, { timeout: 120000 }); await x.click('#decklist [data-do="play"]');
  const pod = (await x.evaluate(() => JSON.parse(localStorage.getItem("podsim.pod")))), did = { cycle: false, land: false, seen: false }; const base2 = base + "#pod=" + pod.join() + "&seat=" + pod.findIndex((s) => s.startsWith("my"));
  const st = () => x.evaluate(() => ({ n: document.querySelector("#dock").dataset.n, ask: document.querySelector("#dock").dataset.ask ?? null, end: !document.querySelector("#end").hidden, hand: [...document.querySelectorAll("#dock .hand button.can")].map((b) => b.dataset.card).filter((n) => / \(for /.test(n)) }));
  const settled = async (n) => { for (let i = 0; i < 2400; i++) { const s = await st(); if (s.end || s.ask && s.n !== n) return s; await x.evaluate(() => document.querySelector("#skip")?.click()); await x.waitForTimeout(25); } throw new Error("no question after a minute"); };
  await x.evaluate(() => localStorage.setItem("podsim.speed", "4"));
  for (let seed = 1; seed < 40 && !(did.cycle && did.land); seed++) {
    await x.goto("about:blank"); await x.goto(`${base2}&seed=${seed}`); let s = await settled(null);
    for (let i = 0; i < 45 && !s.end; i++) {
      const c = /^main/.test(s.ask) && s.hand.find((n) => n.startsWith("Cycler") ? !did.cycle : !did.land);
      if (c) {
        const cyc = c.startsWith("Cycler"); if (!did[cyc ? "cycle" : "land"]) await shot(x, cyc ? "hand-cycler" : "hand-basic");
        await x.waitForTimeout(310); await x.locator("#dock .hand button.can", { hasText: "" }).and(x.locator(`[data-card="${c}"]`)).first().click(); if (cyc) { const b = x.locator("#dock [data-act]", { hasText: /^Cycle/ }).first(); await b.waitFor({ timeout: 10000 }); await shot(x, "cycle"); await x.waitForTimeout(310); await b.click(); } 
        s = await settled(s.n); await x.waitForFunction((t) => document.querySelector("#log").innerText.toLowerCase().includes(t.toLowerCase()), `${cyc ? "cycle" : "land:"} ${c}`, { timeout: 30000 }); did[cyc ? "cycle" : "land"] = true; if (cyc) await shot(x, "cycled"); continue;
      }
      await x.waitForTimeout(310); const sug = x.locator("#dock .sug"); if (await sug.count()) { await sug.first().click(); if (/attack|block/.test(s.ask)) await x.locator("#dock .acts .main").first().click(); } else await x.locator("#dock .hinted, #dock .main").first().click();
      s = await settled(s.n);
    }
  }
  assert.ok(did.cycle, "no cycler was cycled"); assert.ok(did.land, "no stand-in land was played");
  if (x.asked.some((u) => /for%20|%28for|Cycler/i.test(u) && !u.startsWith("data:"))) bad.push("a stand-in was asked for outside");
  // kept before there was a choice: the default
  const y = await visitor(); await y.goto(base); await ready(y); await y.evaluate(() => localStorage.setItem("podsim.decks", JSON.stringify([{ name: "From before", commander: "Sai, Master Thopterist", partner: null, cards: { "Ghost Town": 1, Island: 98 }, bracket: 2 }]))); await y.reload(); await ready(y); await y.click("#tab-decks"); await y.click("#deckpick .tiers:last-child [data-s]"); assert.equal(await y.locator(`${D} :checked`).inputValue(), "mix"); assert.match(await y.locator("#decklist").innerText(), /Stand-ins \(1\)/); await y.context().close(); await x.context().close();
}
// cards that work but for a line: told apart from both, and the line is named in the form, on the deck's page and at the table
{
  const x = await visitor(), LINE = "Artifact landwalk", HALF = { "Absorb": "Daze", "Aetherize": "Vectis Gloves", "Angler Turtle": "Iridescent Angel", "Condemn": "Thwart" }; await x.goto(base); await ready(x); await x.click("#roster [data-add]");
  await x.fill("#list", FEW.split("\n").map((l) => HALF[l.slice(2)] ? `1 ${HALF[l.slice(2)]}` : l).join("\n").replace("Name = Flock", "Name = Half and half")); await says(x, /94 of 100 cards work, 4 more but for a line/);
  { const t = await report(x); assert.match(t, /4 but for a line/); assert.match(t, /2 don’t work yet/); assert.match(t, /Which line is missing/); assert.match(t, /Vectis Gloves works without: Artifact landwalk/i); assert.match(t, /You may return an Island you control to its owner’?.?s hand/); assert.match(t, /What is missing can put its win rate off by about \d points?/); assert.doesNotMatch(t, /No win rate/); assert.match(t, /In place of the 2 missing cards/); }
  await shot(x, "but-for-a-line", true); await x.click("#save"); await x.waitForFunction(() => /Half and half/.test(document.querySelector("#decklist h1")?.textContent ?? "") && !document.querySelector("#decks").hidden, null, { timeout: 120000 });
  assert.match(await x.locator("#decklist").innerText(), /2 of Isperia’s 100 cards don’t work here yet; cyclers take their place\. 4 more work but for a line\./); assert.equal(await x.locator("#decklist em.blank", { hasText: "Lacks a line" }).count(), 4);
  assert.match(await x.locator("#decklist figure", { hasText: LINE }).innerText(), /Works without: Artifact landwalk/); await x.locator("#decklist figure", { hasText: LINE }).scrollIntoViewIfNeeded(); await shot(x, "but-for-a-line-deck");
  const mine = await x.evaluate(() => document.querySelector("#deckpick [aria-pressed=true]").dataset.s);
  // watched: the card is marked, over it the line is named, opened the line is crossed out and the others aren't
  let seen = null; for (let seed = 1; seed < 12 && !seen; seed++) {
    await x.goto("about:blank"); await x.goto(`${base}#pod=${mine},sai,giada,gisa&seed=${seed}`); await x.waitForFunction(() => document.querySelectorAll("#log li").length > 3, null, { timeout: 120000 });
    for (let k = 0; k < 60 && !seen; k++) { await x.evaluate(() => document.querySelector("#nextturn").click()); seen = await x.evaluate(() => [...document.querySelectorAll("#mats .perm")].find((p) => /^(Vectis Gloves|Iridescent)/.test(p.dataset.card))?.dataset.card ?? null); }
  }
  assert.ok(seen, "no such card came onto the table"); const it = x.locator(`#mats .perm[data-card="${seen}"]`).first(); assert.equal(await it.locator(".cut").count(), 1); assert.match(await it.getAttribute("aria-label"), /lacks a line/); assert.equal(await x.locator('#mats .perm[data-card="Island"] .cut').count(), 0);
  if (!phone && shots) { await it.hover(); assert.match(await x.locator("#without").innerText(), /^Works without: (Protection from|Artifact landwalk)/); await shot(x, "but-for-a-line-over"); }
  await it.click(); await x.waitForFunction(() => document.querySelector("#dlg").open); assert.match(await x.locator("#dlg s.gone").innerText(), /^(protection from|artifact landwalk)/i); assert.match(await x.locator("#dlg .lack").innerText(), /doesn’t work here yet\. The rest of the card does\./); assert.equal(await x.locator("#dlg p:has(s.gone)").count(), 1); await shot(x, "but-for-a-line-card");
  await x.click("#dlg .close");
  // a commander that lacks a line has no win rate, one that somebody has read has one
  await x.goto(base); await ready(x); await x.click("#roster [data-add]"); await x.fill("#list", "Commander\n1 Aryel, Knight of Windgrace\n\nDeck\n99 Swamp"); await says(x, /No win rate.*its commander \(Aryel, Knight of Windgrace\) lacks a line here/); await x.fill("#list", "Commander\n1 Alela, Artful Provocateur\n\nDeck\n99 Swamp"); await says(x, /Alela, Artful Provocateur, 100 cards/); assert.match(await report(x), /99 of 100 cards work, 1 more but for a line/); assert.doesNotMatch(await report(x), /No win rate/);
}
// old links go on working
const d = await visitor(); await d.goto(`${base}#pod=sai,wort,brago,giada&seed=5`); await d.waitForFunction(() => document.querySelectorAll("#log li").length > 3, null, { timeout: 120000 }); assert.ok(!d.asked.some((u) => /library\//.test(u)));
await browser.close(); server.close();
console.log(bad.length ? [...new Set(bad)].join("\n") : `adding a deck${phone ? " on a phone" : ""}: all well`); process.exit(bad.length ? 1 : 0);
