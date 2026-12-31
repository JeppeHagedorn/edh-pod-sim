// Pod Sim: the page around the engine. All rules and decisions come from the engine (worker.js -> src/web.rs).
const $ = (s, e = document) => e.querySelector(s), $$ = (s, e = document) => [...e.querySelectorAll(s)];
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const store = {
  get: (k, d) => { try { return JSON.parse(localStorage.getItem("podsim." + k)) ?? d; } catch { return d; } },
  set: (k, v) => { try { localStorage.setItem("podsim." + k, JSON.stringify(v)); return true; } catch { return false; /* private window, or full */ } },
};
const COLOR = { W: "white", U: "blue", B: "black", R: "red", G: "green" };
let site, BR = {}, cards, oracle = {}, pool = [], D = {}, Seat, Added;
// Browsers keep the page for ten minutes: every file carries the build's version, and an old page loads the new one.
const V = new URL(import.meta.url).search;
fetch("version.txt", { cache: "no-store" }).then((r) => r.ok ? r.text() : "").then((v) => {
  if (v && V && `?v=${v}` !== V && new URLSearchParams(location.search).get("v") !== v) location.replace(`?v=${v}${location.hash}`);
}).catch(() => {});
let pod = store.get("pod", null), seed = 1, G = null;

// ---- engine
let broken = 0;
class Engine {
  constructor(boot) { this.boot = boot; this.n = 0; this.pace = 500; this.ups = []; this.start(); }
  start() {
    this.w = new Worker("worker.js" + V); this.wait = new Map(); this.slow = false;
    this.w.onmessage = ({ data }) => { const p = this.wait.get(data.id); this.wait.delete(data.id); data.err ? p[1](new Error(data.err)) : p[0](data.out); };
    this.ready = this.send({ boot: this.boot });
    this.ready.then((r) => this.ups.splice(0).forEach(([ok]) => ok(r)), (e) => this.ups.splice(0).forEach(([, no]) => no(e)));
  }
  send(m) { return new Promise((a, b) => { this.wait.set(++this.n, [a, b]); this.w.postMessage({ id: this.n, ...m }); }); }
  ask(req) { return this.send({ req }); }
  /** How many games to ask for at once: half a second's worth, so that a slow phone soon has something to show and is soon free. */
  batch(most) { return Math.max(1, Math.min(most, Math.round(500 / this.pace))); }
  async sim(req) {
    const t = performance.now(); this.slow = !!req.mc || this.pace * req.n > 1500;
    let r; try { r = await this.ask({ sim: req }); } catch (e) {
      // a game that the engine can't finish is left out (converted cards that nobody has tried together); many of them are an error
      if (req.n === 1) { if (++broken > 40) throw e; return { games: [] }; }
      const games = []; for (let k = 0; k < req.n; k++) games.push(...(await this.sim({ ...req, seed: req.seed + k, n: 1 })).games);
      return { games };
    }
    this.slow = false;
    if (!req.mc) this.pace += ((performance.now() - t) / req.n - this.pace) / 2;
    return r;
  }
  /** A simulation nobody waits for any more: a Monte Carlo game would hold the engine for up to minutes, a quick one on a slow phone for some seconds. Its promise stays open. */
  /** Starts anew with the decks that are there now. (Asked again before it is ready, it answers both when the last one is.) */
  again() { const up = new Promise((...f) => this.ups.push(f)); this.w.terminate(); this.start(); return up; }
  drop() { if (this.slow) { this.w.terminate(); this.start(); } }
}
const dropOld = () => pool.forEach((e) => e.drop());
/** Plays n games spread over the workers; `tick(games so far)` as they come in. `alive()` false stops it. */
async function simulate(decks, from, n, tick, alive = () => true, mc = null) {
  const all = [];
  let k = 0;
  await Promise.all(pool.map(async (e) => {
    while (k < n && alive()) {
      const a = k, size = Math.min(mc ? 1 : e.batch(20), n - a); k += size;
      const r = await e.sim({ decks, seed: from + a, n: size, mc });
      all.push(...r.games);
      if (alive()) tick(all);
    }
  }));
  return all;
}
/** Redraws a box; the button in it that had the keyboard's focus has it again (the one with the same data). */
function redo(box, html) {
  const was = box.contains(document.activeElement) && document.activeElement.closest("button"), same = (b) => JSON.stringify(b.dataset);
  box.innerHTML = html;
  if (was) $$("button", box).find((b) => same(b) === same(was))?.focus({ preventScroll: true });
}
/** 95% either way for w wins in n games. (Two wins and two losses are added: three wins in three games aren't certain.) */
const spread = (w, n) => { const v = (w + 2) / (n + 4), e = 1.96 * Math.sqrt(v * (1 - v) / (n + 4)); return { e, lo: Math.max(0, v - e), hi: Math.min(1, v + e) }; };
/** Of rows [best, next, ...]: is the first one ahead for certain? */
const leads = ([a, b]) => a.g > 0 && (!b || b.g > 0 && a.lo > b.hi);
const share = (games, i) => games.filter((g) => g[1] === i).length / (games.length || 1);

// ---- cards
const img = (name, kind = "normal") => {
  const id = site.images[name]?.[0];
  const s = !id && standsIn(name); if (s) return stand(s, kind);
  return id ? `https://cards.scryfall.io/${kind}/${site.images[name][2] || "front"}/${id[0]}/${id[1]}/${id}.jpg` : name && kind === "normal" ? plate(name) : "";
};
/** A card without a picture: its name on a plate. */
const plate = (name) => {
  const l = [""]; for (const w of name.split(" ")) (l.at(-1) + w).length > 15 ? l.push(w) : l[l.length - 1] += `${l.at(-1) && " "}${w}`;
  return `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 488 680"><rect width="488" height="680" rx="22" fill="#3a2b21"/><g font-family="system-ui,sans-serif" font-size="46" font-weight="700" fill="#f6ecdd" text-anchor="middle">${l.map((x, i) => `<text x="244" y="${320 + (i - (l.length - 1) / 2) * 56}">${esc(x)}</text>`).join("")}</g></svg>`)}`.replace(/[()']/g, (c) => `%${c.charCodeAt(0).toString(16)}`);
};
/** The face of a card that stands in for another one (`fillers` in web/deck.js): plainly what it is, and for which card. No picture of the real one: it would promise what isn't there. */
const LANDS = { Plains: ["#efe3b4", "W"], Island: ["#a9cfe8", "U"], Swamp: ["#b7aeb8", "B"], Mountain: ["#eeab8f", "R"], Forest: ["#a3cfa6", "G"], Wastes: ["#cbc5bf", "C"], Cycler: ["#e9dfd0", ""] };
const stand = ({ as, of }, kind) => {
  const [bg, mana] = LANDS[as], T = (y, size, t, more = "") => `<text x="40" y="${y}" font-size="${size}" text-anchor="start" ${more}>${esc(t)}</text>`, svg = (w, h, x) => `data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" font-family="system-ui,sans-serif" font-weight="700" fill="#241a12" text-anchor="middle">${x}</svg>`).replace(/[()']/g, (c) => `%${c.charCodeAt(0).toString(16)}`)}`;
  if (kind === "art_crop") return !mana ? svg(200, 150, `<rect width="200" height="150" fill="${bg}"/><text x="100" y="72" font-size="50">{1}</text>`) : site.images[as] ? img(as, kind) : svg(200, 150, `<rect width="200" height="150" fill="${bg}"/>`);
  const l = [""]; for (const w of of.split(" ")) (l.at(-1) + w).length > 13 && l.at(-1) ? l.push(w) : l[l.length - 1] += `${l.at(-1) && " "}${w}`;
  const name = l.length > 4 ? [...l.slice(0, 3), `${l[3]}…`] : l, long = Math.max(...name.map((x) => x.length)), size = Math.min(60, 700 / long);
  return svg(488, 680, `<rect width="488" height="680" rx="22" fill="#241a12"/><rect x="16" y="16" width="456" height="648" rx="12" fill="${bg}"/>${T(100, 76, as)}${mana ? T(228, 78, `Tap: {${mana}}`) : `${T(196, 50, "{1}, discard this:")}${T(260, 50, "draw a card")}`}<rect x="16" y="318" width="456" height="346" rx="12" fill="#241a12"/><g fill="#f6ecdd">${T(376, 50, "stands in for", 'font-weight="500"')}${name.map((x, i) => T(446 + i * 62, size, x)).join("")}</g>`);
};
const art = (name) => `background-image:url(${img(name, "art_crop")})`;
const short = (slug) => D[slug].short;
const both = (slug) => [D[slug].commander, D[slug].partner].filter(Boolean), lead = (slug) => both(slug).join(" and ");
const face = (slug) => { const u = img(D[slug].commander, "art_crop"); return u ? `<img src="${u}" alt="">` : `<img src="data:image/svg+xml,${encodeURIComponent(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#6a5342"/><text x="5" y="7.2" font-size="6" font-family="system-ui" font-weight="700" fill="#f6ecdd" text-anchor="middle">${esc(D[slug].short[0])}</text></svg>`)}" alt="">`; };
/** Colours for the four decks of a pod: their own, and where two have the same, the free one that looks least like the rest. */
let tint = {};
const lab = (name) => {
  const h = getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim(), [r, g, b] = [1, 3, 5].map((i) => { const v = parseInt(h.slice(i, i + 2), 16) / 255; return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; });
  const [l, m, s] = [.4122 * r + .5363 * g + .0515 * b, .2119 * r + .6807 * g + .1074 * b, .0883 * r + .2817 * g + .63 * b].map(Math.cbrt);
  return [.2105 * l + .7936 * m - .0041 * s, 1.978 * l - 2.4286 * m + .4506 * s, .0259 * l + .7828 * m - .8087 * s];
};
function paint(slugs) {
  const used = [], far = (a) => Math.min(9, ...used.map((b) => Math.hypot(...lab(a).map((v, i) => v - lab(b)[i]))));
  tint = {};
  // decks of one colour choose first
  for (const s of [...new Set(slugs)].sort((a, b) => D[a].colors.length - D[b].colors.length))
    used.push(tint[s] = D[s].colors.find((x) => !used.includes(x)) || ["teal", "violet", "orange"].filter((x) => !used.includes(x)).sort((a, b) => far(b) - far(a))[0]);
}
/** The bracket of a deck: a number on a small tile, with its name (`full`) or with the name for screen readers only. */
const tile = (b) => `<i class="br b${b}">${b}</i>`;
const badge = (slug, full) => { const b = D[slug].bracket; return !b ? "" : full ? `<span class="tier" title="Bracket ${b}: ${esc(BR[b].about)}">${tile(b)}<span class="sr">Bracket ${b}, </span>${BR[b].name}</span>` : `<span title="Bracket ${b}: ${BR[b].name}"><span class="sr">, bracket </span>${tile(b)}</span>`; };
/** The decks under the names of their brackets, `one` draws each. */
const tiers = () => [...new Set(Object.values(D).map((d) => d.bracket ?? 0))].sort();
const ships = () => Object.keys(D).filter((s) => !D[s].added), added = () => Object.keys(D).filter((s) => D[s].added);
const inTier = (b, of = Object.keys(D)) => of.filter((s) => (D[s].bracket ?? 0) === b).sort((a, b) => short(a).localeCompare(short(b)));
const byTier = (one, more = "") => tiers().filter((b) => inTier(b, ships()).length).map((b) => `<section class="tiers"><h2${b ? ` title="${esc(BR[b].about)}"` : ""}>${b ? `${tile(b)}<span class="sr">Bracket ${b}, </span>${BR[b].name}` : "No bracket yet"}</h2><div>${inTier(b, ships()).map(one).join("")}</div></section>`).join("") + (more || added().length ? `<section class="tiers"><h2>Your decks</h2><div>${added().map(one).join("")}${more}</div></section>` : "");
/** Decks whose blanks make a win rate misleading (`misleads` in web/deck.js) show none until somebody asks for it: `bare` are those that it was asked for. */
let misleads = () => "", margin = () => ({ points: 0 }), doubt = () => "", remark = () => "", standsIn = () => null, missing; const bare = new Set(), mute = (s) => !bare.has(s) && !!D[s] && misleads(D[s]) !== "";
const anyway = (s) => `<button class="anyway" data-anyway="${s}">Show it anyway</button>`;
/** Rows of results: decks without a win rate stand last, by name, because their order would say what the number may not. */
const listing = (a, b) => mute(a.s) - mute(b.s) || (mute(a.s) ? short(a.s).localeCompare(short(b.s)) : 0);
/** Instead of a deck's number: why there is none. */
const instead = (s, tag = "p") => `<${tag} class="why"><b>No win rate</b>, because it would mislead: ${esc(misleads(D[s]))}. ${anyway(s)}</${tag}>`;
/** An interval of the games (`spread`), wider by what a deck's missing cards may do; `off`: the same in words under a number, for a deck that has some. */
const wide = (s, x) => { const m = margin(D[s]).points / 100; return { ...x, noise: x.e, e: x.e + m, lo: Math.max(0, x.lo - m), hi: Math.min(1, x.hi + m) }; };
const off = (s, e) => { const t = doubt(D[s], 100 * e); return t && `<p class="off">${esc(t)}</p>`; };
/** What missing cards mean for the numbers that are shown: a word for each deck of these that has some, and what a deck without a win rate does to the others. */
function holes(slugs) {
  const all = [...new Set(slugs)].filter((s) => D[s]), weak = all.filter((s) => misleads(D[s])), and = (x) => x.join(", ").replace(/, ([^,]*)$/, " and $1");
  const own = all.filter((s) => !mute(s)).map((s) => remark(D[s], short(s))).filter(Boolean).join(" ");
  const others = weak.length && all.length > weak.length ? `The other decks’ numbers are off too, most of them likely too high: they play against ${and(weak.map(short))}, weaker here than in real life.` : "";
  return [own, others].filter(Boolean).join(" ");
}
let again = null;   // (draws the last result in Odds once more)
/** Is a button among the results held down? They aren't drawn anew then: the click would be lost. */
const pressed = () => !!$("#oddsout:active");
document.addEventListener("click", (e) => {
  const s = e.target.closest?.("[data-anyway]")?.dataset.anyway; if (!s) return;
  bare.add(s);
  if (!$("#lobby").hidden) drawLobby();
  if (!$("#odds").hidden) { again?.(); drawFields(); }
  if (!$("#decks").hidden) drawDeck(decked);
  if (!$("#add").hidden) Added.look();
});
const hue = (slug) => tint[slug] || D[slug].colors[0];
const col = (slug) => `--c:var(--${hue(slug)})`;
const cname = (i) => cards[i][0];

const zoom = $("#zoom"), without = $("#without");
/** The printed lines of a card that don't work here, [] for nearly every card. */
let lacking = null; const lacks = (name) => { if (lacking?.of !== cards) { lacking = new Map(cards.filter((c) => c[8]?.length).map((c) => [c[0], c[8]])); lacking.of = cards; } return lacking.get(name) ?? []; };
/** The mark of such a card at the table, and what a screen reader says. */
const cut = (name) => lacks(name).length ? `<b class="cut" title="Lacks a line">✂</b>` : "", cutSays = (name) => lacks(name).length ? ", lacks a line" : "";
const quoted = (l) => l.map((x) => `<q>${pips(esc(x))}</q>`).join(" and ");
function showZoom(name, x, y) {
  without.hidden = true;
  const u = img(name); if (!u || !site) return;
  zoom.src = u; zoom.hidden = false;
  const w = Math.min(300, innerWidth * .44), h = w * 1.394;
  zoom.style.left = `${x + 24 + w > innerWidth ? Math.max(8, x - w - 24) : x + 24}px`;
  zoom.style.top = `${Math.max(8, Math.min(y - h / 2, innerHeight - h - 8))}px`;
  const l = lacks(name); if (l.length) { without.innerHTML = `Works without: ${quoted(l)}`; without.hidden = false; Object.assign(without.style, { left: zoom.style.left, width: `${w}px`, bottom: `${innerHeight - parseFloat(zoom.style.top) - h}px` }); }
}
addEventListener("pointermove", (e) => {
  if (e.pointerType === "touch") return;
  const c = e.target.closest?.("[data-card]");
  if (c) showZoom(c.dataset.card, e.clientX, e.clientY); else zoom.hidden = without.hidden = true;
});
addEventListener("pointerdown", () => { zoom.hidden = without.hidden = true; });
const dlg = $("#dlg");
dlg.addEventListener("click", (e) => { if (e.target === dlg || e.target.closest(".close")) dlg.close(); });
const head = (t) => `<div class="head"><h2>${esc(t)}</h2><button class="close">Close</button></div>`;
function showCards(title, names) {
  dlg.innerHTML = head(title) + (names.length ? `<div class="cards">${names.map((n) => `<figure><img loading="lazy" src="${img(n)}" alt="${esc(n)}"></figure>`).join("")}</div>` : `<p class="dim">No cards here.</p>`);
  dlg.showModal();
}
/** The rules of a card, the lines that don't work here (`gone`, as they are printed) crossed out. */
const struck = (text, gone = []) => {
  // (a whole ability, its modes with it, or some words of a line wherever they stand but in a reminder)
  const L = text.split("\n"), off = L.map(() => false), few = [];
  for (const g of gone) { const l = g.split("\n"), i = L.findIndex((_, k) => l.every((x, n) => L[k + n] === x)); if (i >= 0) l.forEach((_, n) => { off[i + n] = true; }); few.push(g); }
  const cross = (s) => few.reduce((s, g) => { const at = s.toLowerCase().indexOf(g.toLowerCase()); return at < 0 || s.includes("\u0001") ? s : `${s.slice(0, at)}\u0001${s.slice(at, at + g.length)}\u0002${s.slice(at + g.length)}`; }, s);
  return L.map((l, i) => off[i] ? `<p><s class="gone">${pips(esc(l))}</s></p>` : `<p>${pips(esc(l.split(/(\([^)]*\))/).map((s, k) => k % 2 ? s : cross(s)).join(""))).replace(/\u0001/g, `<s class="gone">`).replace(/\u0002/g, "</s>")}</p>`).join("");
};
/** One card, large, with its rules and what the engine does differently. */
function read(name) {
  const c = cards.find((c) => c[0] === name), o = oracle[name];
  zoom.hidden = without.hidden = true;
  dlg.innerHTML = head(name) + `<div class="read">${img(name) ? `<img src="${img(name)}" alt="">` : ""}<div>${o ? `<p><b>${esc(o.type)}</b> ${pips(esc(o.cost))}</p>${struck(o.text, c?.[8])}` : ""}${c?.[8]?.length ? `<p class="lack"><b>${c[8].length > 1 ? "The crossed-out lines don’t" : "The crossed-out line doesn’t"} work here yet.</b> The rest of the card does.</p>` : ""}${standsIn(name) ? `<p class="dim">This card ${esc(c?.[4] || "stands in for another one")}.</p>` : c?.[7] ? `<p class="dim">A blank here, only its cost, its size and its mana count: ${esc(c[4])}.</p>` : c?.[4] ? `<p class="dim">Differs here: ${esc(c[4])}.</p>` : ""}</div></div>`;
  dlg.open || dlg.showModal();
}
const pips = (h) => h.replace(/\{([^{}]{1,3})\}/g, (_, x) => `<i class="pip p${x.replace(/\W/g, "")}">${x === "T" ? "↷" : x}</i>`);
// a long press reads a card
{
  let t = 0, held = false, x = 0, y = 0;
  addEventListener("pointerdown", (e) => {
    held = false; clearTimeout(t);
    const c = e.pointerType === "touch" && !dlg.open && e.target.closest?.("[data-card]"); if (!c) return;
    [x, y] = [e.clientX, e.clientY]; t = setTimeout(() => { held = true; read(c.dataset.card); }, 450);
  }, true);
  addEventListener("pointermove", (e) => { if (Math.hypot(e.clientX - x, e.clientY - y) > 10) clearTimeout(t); }, true);
  for (const k of ["pointerup", "pointercancel", "scroll"]) addEventListener(k, () => clearTimeout(t), true);
  addEventListener("click", (e) => { if (held) { held = false; e.stopPropagation(); e.preventDefault(); } }, true);
  addEventListener("contextmenu", (e) => { if (G && e.target.closest?.("[data-card]") && matchMedia("(pointer:coarse)").matches) e.preventDefault(); });
}
let toastT; const toast = (t) => { const e = $("#toast"); e.textContent = t; e.classList.add("on"); clearTimeout(toastT); toastT = setTimeout(() => e.classList.remove("on"), 2200); };

// ---- lobby
let odds = null, lobbyRun = 0, oddsDone = false;
const purse = () => { $("#purse").textContent = `${store.get("purse", 1000).toLocaleString("en")} points`; };
/** Next to the number of a seat: how far it can be off, for a deck with missing cards. */
const towin = (s, i) => odds && margin(D[s]).points ? `to win, ±${Math.round(100 * wide(s, spread(odds[i] * odds.n, odds.n)).e)}` : "to win";
let mine = store.get("mine", 0);
function drawLobby() {
  paint(pod); if (!(mine >= 0 && mine < 4)) mine = 0;
  redo($("#roster"), byTier((s) => `<button data-s="${s}" aria-pressed="${s === pod[mine]}" title="${esc(D[s].name)}">${face(s)}<span>${esc(short(s)).replace(/[A-Za-z]{12,}/g, (w) => `${w.slice(0, w.length / 2)}&shy;${w.slice(w.length / 2)}`)}</span></button>`, `<button data-add aria-label="Add a deck"><i class="plus">+</i><span>Add a deck</span></button>`));
  $("#sit").textContent = `Play as ${short(pod[mine])}`;
  redo($("#seats"), pod.map((s, i) => `<section class="seat${i === mine ? " mine" : ""}" style="${col(s)};${art(D[s].commander)}">
    ${i === mine ? `<b class="you">Your deck</b>` : `<button class="swap" data-swap="${i}">Change</button>`}
    <div>${badge(s, true)}<h2>${esc(lead(s))}</h2><span>${esc(D[s].name)}</span>
    ${mute(s) ? instead(s, "span") : `<span class="odds" data-i="${i}">${odds ? Math.round(100 * odds[i]) + "%" : "…"} <small>${towin(s, i)}</small></span>`}
    <span class="two">${mute(s) ? "" : `<button data-back="${i}">Back it</button>`}<button data-sit="${i}">Play it</button></span></div></section>`).join(""));
  $("#seed").value = seed;
  purse(); mixed();
}
/** A quiet word when the decks of a pod are more than one bracket apart. */
function mixed() {
  const b = pod.map((s) => D[s].bracket).filter(Boolean), lo = Math.min(...b), hi = Math.max(...b), who = (x) => [...new Set(pod.filter((s) => D[s].bracket === x).map(short))].join(", ").replace(/, ([^,]*)$/, " and $1");
  const t = hi - lo > 1 ? `This pod mixes brackets ${lo} and ${hi}: ${who(hi)} ${/ and /.test(who(hi)) ? "are" : "is"} built for stronger tables than ${who(lo)}.` : "";
  for (const e of $$(".mixed")) { e.hidden = !t; if (e.textContent !== t) e.textContent = t; }
  const h = holes(pod); for (const e of $$(".holes")) { e.hidden = !h; if (e.textContent !== h) e.textContent = h; }
}
const KINDS = { precon: "the precons", playgroup: "the playgroup", added: "your decks" };
const shuffled = (l) => l.map((s) => [Math.random(), s]).sort((a, b) => a[0] - b[0]).map((x) => x[1]);
/** Decks for a random pod by the choice in the lobby: any bracket, one, two neighbours, or a certain one. `me`: the deck they are to meet. */
function draw(k, me = null) {
  const v = $("#from").value, all = shuffled(ships().filter((s) => s !== me));
  if (!v) return all.slice(0, k);
  // precons, the playgroup, or what somebody has added (with others if those are too few)
  if (KINDS[v]) { const l = v === "added" ? shuffled(added().filter((s) => s !== me)) : all.filter((s) => D[s].kind === v); return [...l, ...all.filter((s) => !l.includes(s))].slice(0, k); }
  const b = +v || D[me ?? all[0]].bracket, far = (s) => Math.abs(D[s].bracket - b);
  const next = v === "near" ? shuffled([...new Set(all.filter((s) => far(s) === 1).map((s) => D[s].bracket))])[0] : b;
  const l = all.filter((s) => D[s].bracket === b || D[s].bracket === next);
  // too few decks: the nearest ones join
  if (l.length < k) { toast(`Bracket ${b} has too few decks: its neighbours join in`); l.push(...all.filter((s) => !l.includes(s)).sort((x, y) => far(x) - far(y))); }
  return l.slice(0, k);
}
$("#roster").onclick = (e) => {
  if (e.target.closest("[data-add]")) return Added.add();
  const s = e.target.closest("button")?.dataset.s; if (!s) return;
  // a deck that is at the table already keeps its place
  if (pod.includes(s)) mine = pod.indexOf(s); else { pod[mine] = s; }
  store.set("mine", mine); podChanged(); $(`#roster [data-s="${s}"]`).focus({ preventScroll: true });
};
$("#sit").onclick = () => deal({ seat: mine });
$("#others").onclick = () => {
  const l = draw(3, pod[mine]);
  pod = pod.map((s, i) => i === mine ? s : l.pop()); newSeed(); podChanged();
};
/** The odds of the pod in the lobby, from the fortieth game on: after two or three games they would say 0% and 100%. */
async function lobbyOdds() {
  const me = ++lobbyRun; odds = null; oddsDone = false; $("#oddsnote").textContent = "Playing quick games for the odds…"; drawLobby();
  const n = 400, on = () => me === lobbyRun;
  const show = (g) => { if (g.length < 40) return; odds = Object.assign(pod.map((_, i) => share(g, i)), { n: g.length }); $$(".odds").forEach((e) => { const i = +e.dataset.i; e.firstChild.data = `${Math.round(100 * odds[i])}% `; e.lastElementChild.textContent = towin(pod[i], i); }); $("#oddsnote").textContent = `Odds from ${g.length} quick games`; };
  try { await simulate([...pod], 700000, n, show, on); if (on()) oddsDone = true; } catch (e) { toast(e.message); }
}
$("#seats").addEventListener("click", (e) => {
  const d = e.target.dataset;
  if (d.swap) pickDeck((s) => { pod[+d.swap] = s; podChanged(); });
  if (d.back) deal({ back: +d.back });
  if (d.sit) { store.set("mine", mine = +d.sit); deal({ seat: mine }); }
});
function pickDeck(then) {
  dlg.innerHTML = head("Choose a deck") + `<div class="picks">${byTier((s) => `<button data-s="${s}" style="${art(D[s].commander)}">${esc(lead(s))}</button>`)}</div>`;
  $(".picks", dlg).onclick = (e) => { const s = e.target.dataset.s; if (s) { dlg.close(); then(s); } };
  dlg.showModal();
}
function podChanged() { store.set("pod", pod); lobbyOdds(); drawPods(); }
$("#shuffle").onclick = () => { pod = draw(4); newSeed(); podChanged(); };
const newSeed = () => { seed = 1 + Math.floor(Math.random() * 999999); $("#seed").value = seed; };
$("#seed").onchange = (e) => { seed = Math.max(1, Math.min(4e9, parseInt(e.target.value) || 1)); e.target.value = seed; };
$("#deal").onclick = () => deal({});

// ---- a game at the table
const SPEED = [2.4, 1.5, 1, .5, .2];
async function deal({ back = null, seat = null, at = 0, saved = null, mc = $("#pilot").value ? mcFor(() => true) : null }) {
  stop(); lobbyRun++; run++; halted?.(); dropOld(); // the engines are for the game now
  G = { pod: [...pod], seed, seat, back, mc, tape: saved?.t ?? [], think: 1, moves: saved?.m ?? [], log: [], snaps: [], i: 0, ask: null, winner: null, odds: odds ? [...odds] : null };
  try { await fetchGame(); } catch (e) { return toast(e.message); }
  if (saved) at = Infinity;
  G.link = `pod=${G.pod}&seed=${seed}${seat === null ? "" : `&seat=${seat}`}${mc ? `&mc=${mc.decks.map(Number).join("")}${mc.rollouts === 12 ? "&r=12" : ""}` : ""}`;
  const own = [...new Set(G.pod)].filter((s) => D[s].added);
  if (own.length) { const g = G, l = await Promise.all(own.map(Added.packed)).catch(() => []); if (G !== g) return; G.link += `&with=${l.join(".")}`; }
  location.hash = G.link; remember();
  paint(G.pod);
  show("table");
  G.i = Math.min(at, G.log.length); G.logged = 0; $("#log").innerHTML = "";
  render(); play();
  thinkOn();
}
// ---- the link holds the game: a person's moves, what Monte Carlo chose (so that it needn't think again), and the page they belong to
const through = async (s, b) => new Uint8Array(await new Response(new Blob([b]).stream().pipeThrough(s)).arrayBuffer());
const pack = async (x) => { let s = ""; for (const c of await through(new CompressionStream("deflate-raw"), JSON.stringify(x))) s += String.fromCharCode(c); return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, ""); };
const unpack = async (s) => JSON.parse(new TextDecoder().decode(await through(new DecompressionStream("deflate-raw"), Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0)))));
async function remember() {
  const g = G, n = g?.moves.length;
  if (!g?.link || g.seat == null || !n && !g.saved) return;
  try {
    const s = await pack({ v: V.slice(3), m: g.moves, t: g.tape });
    if (G !== g || g.moves.length !== n) return;
    g.saved = true; history.replaceState(null, "", `#${g.link}&moves=${s}`);
  } catch { /* an old browser: the link opens the start of the game */ }
}
/** Monte Carlo for some of the four decks. */
const mcFor = (f, rollouts = 24) => ({ decks: [0, 1, 2, 3].map(f), rollouts });
/** Monte Carlo runs ahead of the playback, about half a second of thinking at a time. */
async function thinkOn() {
  const g = G; if (g.pumping) return; g.pumping = true;
  try {
    while (G === g && g.thinking) {
      const t = performance.now(), n = g.moves.length;
      await fetchGame(g.log.length);
      if (G !== g) return;
      const ms = performance.now() - t; g.think = Math.max(1, Math.min(40, Math.round(g.think * (ms > 900 ? .5 : ms < 350 ? 2 : 1))));
      if (g.moves.length !== n) continue;
      if (g.waiting) play(); else if (!$("#table").hidden) render();
    }
  } catch (e) { toast(e.message); } finally { g.pumping = false; }
}
async function fetchGame(from = 0) {
  const g = G, r = await pool[0].ask({ game: { decks: G.pod, seed: G.seed, seat: G.seat, moves: g.moves, from, mc: g.mc, tape: g.tape, think: g.think } });
  if (G !== g) return;
  // (the table at the last line may have changed since: an answer doesn't always write one)
  G.log.length = r.from; G.snaps.length = r.from;
  G.log.push(...r.log); G.snaps.push(r.first, ...r.snaps);
  Object.assign(G, { seats: r.seats, names: r.names, me: r.human, ask: r.ask?.ask === "think" ? null : r.ask, fights: r.fights ?? [], thinking: r.ask?.ask === "think", tape: r.tape || [], winner: r.winner, done: !r.ask });
  if (!G.thinking) remember();
  G.slug = r.seats.map((k) => G.pod[k]);
  G.label = G.slug.map((s, p) => short(s) + (G.slug.filter((x) => x === s).length > 1 ? ` ${p + 1}` : ""));
  // the names worth linking in the log, longest first
  const n = [...new Set(G.slug.flatMap((s) => [...Object.keys(D[s].deal ?? D[s].cards), ...both(s)]).concat(cards.filter((c) => c[3]).map((c) => c[0])))].filter((x) => x.length > 3);
  G.re = new RegExp(`P([1-4]) (?:${Object.keys(D).join("|")})|(${n.sort((a, b) => b.length - a.length).map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`, "g");
}
const who = (p) => `<span class="p" style="${col(G.slug[p])}">${esc(G.label[p])}</span>`;
/** The engine's words with players and cards marked up. */
function say(s) {
  let out = "", last = 0;
  for (const m of s.matchAll(G.re)) {
    out += esc(s.slice(last, m.index)); last = m.index + m[0].length;
    out += m[1] ? who(m[1] - 1) : `<span class="c" data-card="${esc(m[2])}">${esc(m[2])}</span>`;
  }
  return pips(out + esc(s.slice(last)));
}
const plain = (s) => s.replace(new RegExp(`P([1-4])(?: (?:${Object.keys(D).join("|")}))?(?![\\w/])`, "g"), (_, p) => G.label[p - 1]);
function line(s) {
  const t = s.match(/^== turn (\d+) \(round (\d+)\) P(\d)/);
  if (t) return { cls: "turn", html: `Round ${t[2]}: ${who(t[3] - 1)}`, turn: true, wait: 700 };
  if (/^\s*hand:/.test(s)) return null;
  const pad = s.match(/^ */)[0].length;
  s = s.replace(/\*{3} ?/g, "");
  const out = say(s).trim();
  const mc = s.match(/^\s*\[(MC .+)\]$/);
  if (mc) return { cls: "sub", html: out.trim().replace(/^\[MC (.+)\]$/, "Monte Carlo $1"), wait: 700 };
  const act = /^\s*(cast|attack|activate|equip|cycle|land:)/.test(s);
  return { cls: pad >= 4 ? "sub" : act ? "big" : "", html: out[0].toUpperCase() + out.slice(1), wait: /^\s*cast/.test(s) ? 1000 : act ? 650 : 480 };
}

let timer = null, playing = false;
function stop() { playing = false; if (G) G.waiting = false; clearTimeout(timer); $("#play").textContent = "Play"; }
function play() {
  const wait = () => { G.waiting = true; playing = true; $("#play").textContent = "Pause"; render(); };
  if (G.i >= G.log.length) { if (G.thinking) wait(); else { G.waiting = false; stop(); render(); } return; }
  playing = true; G.waiting = false; $("#play").textContent = "Pause";
  const tick = () => {
    if (!playing) return;
    step(1);
    if (G.i >= G.log.length) { if (G.thinking) return wait(); return stop(); }
    timer = setTimeout(tick, (line(G.log[G.i - 1])?.wait ?? 0) * SPEED[$("#speed").value] * (G.me != null && G.snaps[G.i].active === G.me ? .4 : 1));
  };
  clearTimeout(timer); timer = setTimeout(tick, 250);
}
function step(d) {
  let i = G.i;
  do i += d; while (i > 0 && i < G.log.length && !line(G.log[i - 1]));
  go(i);
}
function go(i) { G.prev = G.snaps[G.i]; G.i = Math.max(0, Math.min(i, G.log.length)); render(); }
function turnStep(d) {
  stop();
  let i = G.i + d;
  while (i > 0 && i < G.log.length && !G.log[i - 1].startsWith("==")) i += d;
  go(i);
}

function tiles(s, list, key) {
  const old = new Set((G.prev || s).bf.map((m) => m[0])), group = new Map();
  for (const m of list) {
    const k = m[6] >= 0 || m[7] ? m[0] : [m[1], m[3], m[4], m[5], m[8], m[9], m[13], m[14], Seat.tile(m[0])].join();
    group.has(k) ? group.get(k).push(m) : group.set(k, [m]);
  }
  return [...group.values()].map((g) => {
    const m = [...g[0]], n = cname(m[1]), [lit = "", says = ""] = Seat.tile(m[0]) ?? [], to = m[7] && s.bf.find((x) => x[0] === m[7]);
    // (a battle: its name below, without the "Invasion of" that they all begin with, who protects it in the corner where a creature has its size)
    const by = /^protected by P([1-4])$/.exec(m[14])?.[1] - 1, held = by >= 0;
    m[14] = m[14] && m[14].replace(/\bP([1-4])$/, (_, k) => G.label[k - 1]);
    const mark = g.length > 1 ? `×${g.length}` : m[9] ? `${m[9]}●` : m[8] ? `${m[8] > 0 ? "+" : ""}${m[8]}` : "";
    return `<button class="perm${m[3] ? " tapped" : ""}${m[6] >= 0 ? " attack" : ""}${old.has(m[0]) ? "" : " new"}${lit && ` lit ${lit}`}" data-card="${esc(n)}" data-ids="${g.map((x) => x[0])}"${m[6] >= 0 ? ` data-to="${m[6]}"` : ""} style="${art(n)}" aria-label="${esc(n)}${cutSays(n)}${m[13] ? `, now a ${esc(m[13])}` : ""}${m[14] ? `, ${held ? "" : "counters: "}${esc(m[14])}${held ? `, defense ${m[9]}` : ""}` : ""}${m[3] ? ", tapped" : ""}${lit ? `, ${{ can: "can be used", target: "can be chosen", chosen: "chosen", foe: "attacks you" }[lit]}` : ""}">
      <em>${says ? esc(says) : to ? `on ${esc(cname(to[1]))}` : esc((m[14] && !held ? `${m[14]} · ` : "") + (m[13] ? `${m[13]}: ${n}` : held ? n.replace(/^Invasion of /, "") : n))}</em>${m[10] ? `<u>${m[4]}/${m[5]}</u>` : held ? `<u class="guard" style="${col(G.slug[by])}" title="protected by ${esc(G.label[by])}">${esc(G.label[by])}</u>` : ""}${mark ? `<s>${mark}</s>` : ""}${cut(n)}</button>`;
  }).join("");
}
const pool6 = (l) => pips(l.map((n, k) => n > 0 ? n > 6 ? `${n} {${"WUBRGC"[k]}}` : `{${"WUBRGC"[k]}}`.repeat(n) : "").join(""));
function mat(s, p) {
  const q = s.pl[p], was = G.prev?.pl[p].life ?? q.life, d = q.life - was, mine = s.bf.filter((m) => m[2] === p);
  const land = (m) => cards[m[1]][1] === "land" && !m[10];
  const c = mine.filter((m) => m[10]), o = mine.filter((m) => !m[10] && !land(m)), l = mine.filter(land);
  const hide = G.me != null && p !== G.me && !G.done && !q.open;
  return `<section class="mat${s.active === p ? " active" : ""}${q.alive ? "" : " dead"} ${Seat.mat(p)}${c.length + o.length > 12 ? " full" : ""}" style="${col(G.slug[p])}" data-p="${p}">
    <div class="who">${face(G.slug[p])}<div><b>${esc(G.label[p])}</b><span>${[!q.alive ? "out" : p === G.me ? "you" : s.monarch === p ? "monarch" : q.cmd && q.partner ? "commanders ready" : q.cmd || q.partner ? "commander ready" : "", ...(q.alive && q.quest ? q.quest.split(", ") : []).map((x) => x === "initiative" ? `<em class="quest" title="Has the initiative: ventures into the Undercity each upkeep, until a creature deals this player combat damage">initiative</em>` : `<em class="quest" title="The room of the dungeon this player is in">dungeon: ${esc(x)}</em>`)].filter(Boolean).join(" · ")}${q.energy && q.alive ? ` ⚡${q.energy}` : ""}${q.alive && q.pool.some((n) => n > 0) ? ` <em class="pool" title="Mana in the pool">${pool6(q.pool)}</em>` : ""}${q.top != null && q.alive ? ` <em class="top" data-card="${esc(cname(q.top))}">Top: ${esc(cname(q.top))}</em>` : ""}</span></div>
    <div class="zones"><button data-zone="hand"${hide ? " disabled" : ""}>Hand ${q.hand.length}</button><button data-zone="gy">Grave ${q.gy.length}</button></div>
    <div class="life">${Math.max(q.life, -99)}${d ? `<i class="${d > 0 ? "up" : "down"}">${d > 0 ? "+" : "−"}${Math.abs(d)}</i>` : ""}</div></div>
    <div class="field">${c.length ? `<div class="line">${tiles(s, c)}</div>` : ""}${o.length ? `<div class="line">${tiles(s, o)}</div>` : ""}${l.length ? `<div class="line lands">${tiles(s, l)}</div>` : ""}</div></section>`;
}
function render() {
  const s = G.snaps[G.i], end = G.i >= G.log.length;
  if (G.me != null && end && G.ask) Seat.open(G.ask, s, G.me, G.moves.length); else Seat.close();
  const at = document.activeElement?.closest?.("#mats .perm")?.dataset.ids.split(",")[0];
  // clockwise: top left, top right, bottom right, bottom left (you)
  const first = G.me == null ? 0 : (G.me + 1) % 4, order = [0, 1, 3, 2].map((k) => (first + k) % 4);
  // only what changed is redrawn, so a click during playback doesn't lose its target
  const box = $("#mats");
  while (box.children.length < 4) box.append(document.createElement("div"));
  order.forEach((p, k) => {
    const h = mat(s, p), el = box.children[k];
    el.className = p === G.me ? "me" : "";
    if (el.html === h) return;
    const y = $(".field", el)?.scrollTop || 0;
    el.innerHTML = h; el.html = h;
    $(".field", el).scrollTop = y;
  });
  if (at && !document.activeElement?.closest("#mats")) $$("#mats .perm").find((t) => t.dataset.ids.split(",").includes(at))?.focus({ preventScroll: true });
  drawArrows(); drawLog(); drawLives(); drawDock(s, end);
  const over = end && G.done;
  $("#end").hidden = !over || G.peek;
  if (over && !G.peek) drawEnd(s);
}
function drawArrows() {
  const box = $("#felt").getBoundingClientRect();
  $("#arrows").innerHTML = $$("#mats [data-to]").map((a) => {
    const f = a.getBoundingClientRect(), t = $(`.mat[data-p="${a.dataset.to}"] .life`).getBoundingClientRect();
    return arrow(f, t, box);
  }).join("") + Seat.links().map(([a, p, b]) => {
    const f = tileOf(a), t = p == null ? tileOf(b) : $(`.mat[data-p="${p}"] .life`); if (!f || !t) return "";
    return arrow(f.getBoundingClientRect(), t.getBoundingClientRect(), box, p == null ? "#8fe3a8" : "#ffd27a", p == null);
  }).join("");
}
const tileOf = (id) => $$("#mats .perm").find((t) => t.dataset.ids.split(",").includes(String(id)));
function arrow(f, t, box, color = "#ffd27a", mid = false) {
    const [x, y, u, v] = [f.x + f.width / 2 - box.x, f.y + f.height / 2 - box.y, (mid ? t.x + t.width / 2 : t.x - 4) - box.x, t.y + t.height / 2 - box.y];
    const mx = (x + u) / 2 + (v - y) * .08, my = (y + v) / 2 - (u - x) * .06;
    return `<path d="M${x} ${y}Q${mx} ${my} ${u} ${v}" fill="none" stroke="${color}" stroke-width="3" stroke-linecap="round" opacity=".85"/><circle cx="${u}" cy="${v}" r="7" fill="${color}"/>`;
}
function drawLog() {
  const el = $("#log");
  if (G.logged > G.i) { $$("li", el).filter((l) => +l.dataset.i > G.i).forEach((l) => l.remove()); G.logged = G.i; }
  let h = "";
  for (let i = G.logged; i < G.i; i++) { const l = line(G.log[i]); if (l) h += `<li class="${l.cls}" data-i="${i + 1}">${l.html}</li>`; }
  G.logged = G.i;
  el.insertAdjacentHTML("beforeend", h);
  $(".now", el)?.classList.remove("now");
  el.lastElementChild?.classList.add("now");
  el.parentElement.scrollTop = 1e9;
}
$("#log").onclick = (e) => { const l = e.target.closest("li"); if (l) { stop(); go(+l.dataset.i); } };
function drawLives() {
  const svg = $("#lives"), w = svg.clientWidth, h = svg.clientHeight, n = Math.max(G.log.length, 1), max = Math.max(45, ...G.snaps.slice(0, G.i + 1).flatMap((s) => s.pl.map((q) => q.life)));
  const x = (i) => i / n * (w - 12) + 6, y = (l) => h - 5 - Math.max(l, 0) / max * (h - 10);
  let out = `<line x1="6" x2="${w - 6}" y1="${y(0)}" y2="${y(0)}" stroke="#4a392d"/>`;
  for (let p = 0; p < 4; p++) {
    let d = `M${x(0)} ${y(40)}`, last = 40;
    for (let i = 1; i <= G.i; i++) { const l = G.snaps[i].pl[p].alive ? G.snaps[i].pl[p].life : 0; if (l !== last || i === G.i) { d += `H${x(i)}V${y(l)}`; last = l; } }
    out += `<path d="${d}" fill="none" style="stroke:var(--${hue(G.slug[p])})" stroke-width="2"/>`;
  }
  svg.innerHTML = out + `<line x1="${x(G.i)}" x2="${x(G.i)}" y1="0" y2="${h}" stroke="#ffd27a" stroke-width="2"/>`;
  svg.setAttribute("aria-valuenow", G.i); svg.setAttribute("aria-valuemax", n); svg.setAttribute("aria-valuemin", 0);
}
{
  const svg = $("#lives"), to = (e) => { const r = svg.getBoundingClientRect(); stop(); go(Math.round((e.clientX - r.x - 6) / (r.width - 12) * G.log.length)); };
  svg.onpointerdown = (e) => { svg.setPointerCapture(e.pointerId); to(e); };
  svg.onpointermove = (e) => { if (svg.hasPointerCapture(e.pointerId)) to(e); };
}
$("#mats").addEventListener("pointerdown", (e) => { if (e.pointerType === "mouse" && e.target.closest("button")) stop(); });
$("#mats").addEventListener("click", (e) => {
  const z = e.target.closest("[data-zone]"), c = e.target.closest(".perm");
  if (z) {
    const p = +z.closest(".mat").dataset.p, s = G.snaps[G.i];
    stop(); showCards(`${G.label[p]}'s ${z.dataset.zone === "hand" ? "hand" : "graveyard"}`, s.pl[p][z.dataset.zone].map(cname));
  } else if (c) { if (!Seat.clickPerm(c.dataset.ids.split(",").map(Number))) { stop(); read(c.dataset.card); } }
  else { const m = e.target.closest(".mat"); if (m) Seat.clickPlayer(+m.dataset.p); }
});

// ---- your decisions (seat.js); without a question the panel shows a hand
function drawDock(s, end) {
  const el = $("#dock"), p = G.me ?? s.active;
  if (Seat.asking) return Seat.draw();
  el.classList.remove("busy");
  const html = `${Seat.hand(s, p)}<div class="panel"><div class="q"><div class="t"><h3>${G.me == null ? `${esc(G.label[p])}'s hand` : end ? "Your hand" : s.active === p ? "Your turn" : `${esc(G.label[s.active])}'s turn`}</h3>${end && G.thinking ? "<p>Thinking…</p>" : ""}</div>
    <div class="acts">${G.me != null && !end ? `<button id="skip" class="main">Skip to my move</button>` : ""}${G.me != null && G.moves.length ? `<button id="unmove" class="low">Undo</button>` : ""}</div></div></div>`;
  if (el.html !== html) { el.innerHTML = html; el.html = html; }
}
/** Something was chosen or let go of: nothing on the table is new. */
function redraw() { G.prev = G.snaps[G.i]; render(); }
$("#dock").addEventListener("click", (e) => { if (e.target.id === "skip") { stop(); go(G.log.length); } else if (e.target.id === "unmove") { stop(); undo(); } });
async function move(m) {
  if (G.busy) return; G.busy = true;
  const from = G.log.length;
  G.moves.push(m);
  try { await fetchGame(from); G.peek = false; play(); thinkOn(); } catch (e) { G.moves.pop(); $("#dock").classList.remove("busy"); toast(e.message); } finally { G.busy = false; }
}
/** Does the person want to be asked after each spell of their own? */
const held = () => !!G.moves.findLast((m) => "hold" in m)?.hold;
async function undo() {
  if (G.busy || !G.moves.length) return; G.busy = true;
  // (the switch for one's own spells is among the moves, but it is no answer: it stays as it is)
  const on = held(), at = G.moves.findLastIndex((m) => !("hold" in m)), n = Math.max(0, at);
  G.moves.length = n;
  if (at >= 0 && held() !== on) G.moves.push({ hold: on });
  G.tape = G.tape.filter((t) => t[0] <= n);
  try { await fetchGame(); G.logged = 0; $("#log").innerHTML = ""; G.prev = null; go(G.log.length); thinkOn(); } catch (e) { toast(e.message); } finally { G.busy = false; }
}
Seat = (await import("./seat.js" + V)).makeSeat({ cut, cutSays,
  $, $$, esc, img, art, face, cname, say, plain, redraw, undo, read, send: move, held, fights: () => G.fights,
  label: (p) => G.label[p],
  deckArt: Object.assign((p) => art(D[G.slug[p]].commander), { waiting: (p, q) => [q.cmd && D[G.slug[p]].commander, q.partner && D[G.slug[p]].partner].filter(Boolean) }),
  rules: Object.assign((s) => pips(esc(s)), { text: (name) => oracle[name]?.text ?? "" }),
});

function drawEnd(s) {
  const w = G.winner, el = $("#end");
  if (w == null) { el.innerHTML = `<h2>Nobody won</h2><button id="again" class="main">New game</button>`; }
  else {
    const slug = G.slug[w]; let note = "";
    if (G.back != null) {
      const hit = G.seats[w] === G.back;
      G.pay ??= hit ? Math.round(100 / Math.max(G.odds?.[G.back] || .25, .02)) - 100 : -100;
      if (!G.paid) { G.paid = true; store.set("purse", Math.max(0, store.get("purse", 1000) + G.pay)); purse(); }
      note = hit ? `You backed the winner: +${G.pay} points.` : `You backed ${D[G.pod[G.back]].short}: ${G.pay} points.`;
    } else if (G.me != null) note = w === G.me ? "That's your win." : "Better luck next game.";
    el.style.cssText = `${col(slug)};--art:url(${img(D[slug].commander, "art_crop")})`;
    el.innerHTML = `${face(slug)}<h2>${G.me === w ? "You win" : `${esc(G.label[w])} wins`}</h2><p>Round ${Math.ceil(s.turn / 4)}, with ${s.pl[w].life} life left. ${note}</p>
      <div class="row">${G.seat != null ? `<button id="more" class="main">Play again</button><button id="again">Other decks</button><button id="regret">Undo my last move</button>` : `<button id="again" class="main">New game</button>`}<button id="look">See the final table</button></div>`;
  }
  $("#again").onclick = () => { newSeed(); leave(); };
  if ($("#more")) { $("#more").onclick = () => { newSeed(); deal({ seat: G.seat, mc: G.mc }); }; $("#regret").onclick = undo; }
  if ($("#look")) $("#look").onclick = () => { G.peek = true; el.hidden = true; };
}
const leave = () => { stop(); G = null; history.replaceState(null, "", location.pathname); show("lobby"); oddsDone ? drawLobby() : lobbyOdds(); };
$("#leave").onclick = $("#leave2").onclick = leave;
$("#share2").onclick = () => $("#share").click();
$("#home").onclick = (e) => { e.preventDefault(); leave(); };
$("#share").onclick = async () => { try { await navigator.clipboard.writeText(location.href); toast("Link copied"); } catch { prompt("Copy this link:", location.href); } };
$("#play").onclick = () => { if (playing) stop(); else { if (G.i >= G.log.length && G.done) { G.peek = false; G.i = 0; G.logged = 0; $("#log").innerHTML = ""; } play(); } };
$("#prev").onclick = () => { stop(); step(-1); }; $("#next").onclick = () => { stop(); step(1); };
$("#prevturn").onclick = () => turnStep(-1); $("#nextturn").onclick = () => turnStep(1);
$("#speed").value = store.get("speed", 2); $("#speed").oninput = (e) => store.set("speed", +e.target.value);
addEventListener("keydown", (e) => {
  if (!G || $("#table").hidden || dlg.open || /INPUT|SELECT/.test(e.target.tagName)) return;
  if (Seat.key(e)) return e.preventDefault();
  if (e.key === "ArrowRight") e.shiftKey ? turnStep(1) : $("#next").click();
  else if (e.key === "ArrowLeft") e.shiftKey ? turnStep(-1) : $("#prev").click();
  else if (e.key === " " && e.target.tagName !== "BUTTON") $("#play").click(); else return;
  e.preventDefault();
});
addEventListener("resize", () => { if (G && !$("#table").hidden) { drawArrows(); drawLives(); } });

// ---- odds
let run = 0, simMc = null;
function drawPods() {
  const was = $("#simpilot").value;
  $("#simpilot").innerHTML = `<option value="">Quick</option><option value="all">Monte Carlo, all four</option>${pod.map((s, i) => `<option value="${i}">Monte Carlo, only ${esc(short(s))}</option>`).join("")}`;
  $("#simpilot").value = was; if ($("#simpilot").selectedIndex < 0) $("#simpilot").value = "";
  redo($("#oddspod"), pod.map((s, i) => `<button data-i="${i}" style="${col(s)}">${face(s)}${esc(short(s))}${badge(s)}</button>`).join(""));
  mixed();
}
$("#oddspod").onclick = (e) => { const b = e.target.closest("button"); if (b) pickDeck((s) => { pod[+b.dataset.i] = s; podChanged(); runPod(); }); };
/** Monte Carlo is some hundred times slower: fewer games and playouts. */
function simPilot() { const v = $("#simpilot").value; return v === "" ? null : mcFor((i) => v === "all" || i === +v, 12); }
function gameCounts() {
  const l = $("#simpilot").value === "" ? [500, 2000, 10000] : [40, 100, 400];
  $("#games").innerHTML = l.map((x, i) => `<option value="${x}"${i === ($("#simpilot").value === "" ? 1 : 0) ? " selected" : ""}>${x.toLocaleString("en")}</option>`).join("");
}
$("#simpilot").onchange = gameCounts;
/** Says how long is left; `done()` when the run is over. */
function watchRun(total) {
  const t = performance.now(), el = $("#simnote");
  const all = (v) => { $("#run").disabled = $("#every").disabled = v; $$("#fields [data-field]").forEach((b) => { b.disabled = v; }); };
  all(true); $("#halt").hidden = false;
  el.hidden = false; el.textContent = "Playing the first games…";
  return {
    at: (n) => { const s = (performance.now() - t) / n * (total - n) / 1000; el.hidden = n >= total; el.textContent = `${n} of ${total.toLocaleString("en")} games, about ${s > 90 ? `${Math.round(s / 60)} minutes` : `${Math.ceil(s)} seconds`} left`; },
    done: () => { all(false); $("#halt").hidden = true; el.hidden = true; },
  };
}
$("#halt").onclick = () => { run++; halted?.(); dropOld(); };
let halted = null;
async function runPod() {
  dropOld();
  const me = ++run, mc = simPilot(), p = [...pod], n = +$("#games").value, from = 1 + Math.floor(Math.random() * 1e6);
  const lab = p.map((s, i) => short(s) + (p.filter((x) => x === s).length > 1 ? ` ${i + 1}` : ""));
  const draw = (g, end) => {
    const N = g.length, rows = p.map((s, i) => { const w = share(g, i); return { s, i, w, g: N, ...wide(s, spread(w * N, N)) }; }).sort((a, b) => b.w - a.w);
    // (the first one is named with its number only if that may be shown; decks without one stand last)
    const top = rows[0]; $("#oddstitle").textContent = end || leads(rows) ? mute(top.s) ? `No win rate for ${lab[top.i]}` : `${lab[top.i]} wins ${Math.round(100 * top.w)}% of this pod` : "No clear leader yet in this pod";
    rows.sort(listing);
    const max = 60, pct = (x) => Math.min(100, Math.max(0, x * 100 / max * 100));
    const r = new Map(); g.forEach((x) => r.set(x[2], (r.get(x[2]) || 0) + 1));
    const lo = Math.min(...r.keys()), hi = Math.max(...r.keys()), most = Math.max(...r.values());
    const cols = Array.from({ length: hi - lo + 1 }, (_, k) => lo + k), won = g.filter((x) => x[1] >= 0), first = won.filter((x) => x[3] === 0).length / (won.length || 1);
    const quick = won.reduce((a, b) => b[2] < a[2] ? b : a, won[0]), long = won.reduce((a, b) => b[2] > a[2] ? b : a, won[0]), dog = rows.findLast((x) => !mute(x.s)) ?? rows[0], upset = won.find((x) => x[1] === dog.i);
    const odd = holes(p), link = (x, t) => x ? `<button data-seed="${x[0]}">${t}</button>` : "";
    redo($("#oddsout"), `<div class="bars">${rows.map((x) => `<div class="bar" style="${col(x.s)}">${face(x.s)}<b>${esc(lab[x.i])}</b>${mute(x.s) ? instead(x.s) : `<output>${(100 * x.w).toFixed(1)}% <small>±${(100 * x.e).toFixed(1)}</small></output>
      <div class="track"><div style="width:${pct(x.w)}%"></div><i style="left:${pct(x.lo)}%;width:${pct(x.hi) - pct(x.lo)}%"></i></div>${off(x.s, x.noise)}`}</div>`).join("")}<p class="dim">Dashed line: an even 25%. ${N.toLocaleString("en")} of ${n.toLocaleString("en")} games.</p>${odd ? `<p class="note">${esc(odd)}</p>` : ""}</div>
      <div class="block"><h2>When the game ends</h2><div><div class="hist">${cols.map((k) => `<div style="height:${100 * (r.get(k) || 0) / most}%" title="Round ${k}: ${r.get(k) || 0} games (${(100 * (r.get(k) || 0) / N).toFixed(1)}%)"></div>`).join("")}</div><div class="axis">${cols.map((k) => `<span>${cols.length < 14 || k % 2 === 0 ? k : ""}</span>`).join("")}</div></div>
      <p>Last round of the game. The player going first won ${Math.round(100 * first)}%.</p>
      <h2>Watch one of these</h2><div class="row">${link(quick, `Quickest: round ${quick?.[2]}`)}${link(long, `Longest: round ${long?.[2]}`)}${link(upset, `${esc(lab[dog.i])} wins`)}</div></div>`);
  };
  const w = watchRun(n); simMc = mc; halted = w.done;
  try { let t = 0; const g = await simulate(p, from, n, (x) => { if (performance.now() - t > 120 && !pressed()) { t = performance.now(); (again = () => draw(x))(); w.at(x.length); } }, () => me === run, mc); if (me === run) (again = () => draw(g, true))(); } catch (e) { toast(e.message); }
  if (me === run) w.done();
}
$("#run").onclick = runPod;
$("#oddsout").onclick = (e) => { const s = e.target.dataset.seed; if (s) { seed = +s; odds = null; deal({ mc: simMc && { ...simMc } }); } };
// ---- one deck against a field: random threes of the precons, of the playgroup, of a bracket, of all; the results stay next to each other
let fd = null, fields = {};
const FIELD = { precon: ["The precons", (s) => D[s].kind === "precon"], playgroup: ["The playgroup", (s) => D[s].kind === "playgroup"], tier: ["Bracket", (s) => D[s].bracket === +ftier], any: ["Any random pod", () => true] };
let ftier = null;
/** Who is in it; the decks of the nearest brackets join a bracket that has too few. */
function crowd(k) {
  const l = ships().filter((s) => s !== fd), own = l.filter(FIELD[k][1]);
  return own.length >= 3 ? own : [...own, ...l.filter((s) => !own.includes(s)).sort((a, b) => Math.abs(D[a].bracket - ftier) - Math.abs(D[b].bracket - ftier))].slice(0, 3);
}
function drawFields() {
  if (!fd || !D[fd]) fd = pod[mine];
  ftier ??= D[fd].bracket;
  const box = $("#fields"), going = $("#run").disabled;
  $("#fielddeck").innerHTML = `<button style="--c:var(--${D[fd].colors[0]})">${face(fd)}${esc(short(fd))}${badge(fd)}</button>`;
  // (a deck without a win rate has nothing to run here: the reason stands in its place)
  box.hidden = mute(fd);
  redo(box, mute(fd) ? "" : Object.entries(FIELD).map(([k, [t]]) => {
    const id = k === "tier" ? `tier${ftier}` : k, x = fields[id], n = x?.g || 0, v = n ? x.w / n : 0, e = wide(fd, spread(x?.w || 0, n)), pct = (y) => Math.min(100, y / .6 * 100), l = crowd(k);
    const foes = n && !x.on ? Object.entries(x.by).filter(([, a]) => a[1] >= n / 40).sort((a, b) => b[1][0] / b[1][1] - a[1][0] / a[1][1]) : [];
    return `<section class="fieldof" style="--c:var(--${D[fd].colors[0]})"><h3>${k === "tier" ? `<label>Bracket <select id="ftier" aria-label="Bracket">${tiers().filter((b) => b && ships().some((s) => D[s].bracket === b)).map((b) => `<option${b === ftier ? " selected" : ""}>${b}</option>`).join("")}</select></label>` : t}</h3>
      <output>${n ? `${(100 * v).toFixed(1)}% <small>±${(100 * e.e).toFixed(1)}</small>` : `<small>${l.length} decks</small>`}</output>
      <div class="track">${n ? `<div style="width:${pct(v)}%"></div><i style="left:${pct(e.lo)}%;width:${pct(e.hi) - pct(e.lo)}%"></i>` : ""}</div>
      <p class="dim">${n ? `${(off(fd, e.noise) && `<span class="off">${esc(doubt(D[fd], 100 * e.noise))}</span>`)}${n.toLocaleString("en")} games against three of ${l.length} decks.${foes.length > 3 ? ` Hardest: ${esc(foes.slice(0, 2).map(([s]) => short(s)).join(", "))}. Easiest: ${esc(foes.slice(-2).map(([s]) => short(s)).join(", "))}.` : ""}` : k === "precon" ? "Out of the box, as they were sold." : k === "playgroup" ? "Decks built by hand." : k === "tier" ? `${esc(BR[ftier].name)}: its decks here.` : "Precons and playgroup, every bracket."}</p>
      ${x?.on ? `<button data-halt>Stop</button>` : `<button data-field="${k}"${going ? " disabled" : ""}>${n ? "Play more" : "Run"}</button>`}</section>`;
  }).join(""));
  const h = mute(fd) ? instead(fd, "span") : esc(holes([fd])); $("#fieldnote").hidden = !h; $("#fieldnote").innerHTML = h;
}
async function runField(k) {
  dropOld();
  const me = ++run, n = +$("#games").value, mc = simPilot() ? mcFor((i) => $("#simpilot").value === "all" || i === 0, 12) : null, s = fd, id = k === "tier" ? `tier${ftier}` : k, l = crowd(k), from = 1 + Math.floor(Math.random() * 1e6);
  const x = fields[id] ??= { w: 0, g: 0, by: {} }, w = watchRun(n); halted = w.done; x.on = true; drawFields();
  let asked = 0, N = 0, last = 0;
  try {
    await Promise.all(pool.map(async (e) => {
      while (asked < n && me === run) {
        const foes = shuffled(l).slice(0, 3), a = asked, size = Math.min(mc ? 1 : e.batch(12), n - a); asked += size;
        const r = await e.sim({ decks: [s, ...foes], seed: from + a, n: size, mc });
        if (me !== run) return;
        for (const g of r.games) { x.g++; if (g[1] === 0) x.w++; foes.forEach((f, i) => { const b = x.by[f] ??= [0, 0]; b[1]++; if (g[1] === i + 1) b[0]++; }); }
        N += size; w.at(N);
        if (performance.now() - last > 200) { last = performance.now(); drawFields(); }
      }
    }));
  } catch (e) { toast(e.message); }
  x.on = false; if (me === run) w.done(); drawFields();
}
const against = (s) => { if (fd !== s) { fd = s; fields = {}; ftier = D[s].bracket; } drawFields(); };
$("#fielddeck").onclick = () => pickDeck((s) => { run++; halted?.(); against(s); });
$("#fields").onclick = (e) => { const k = e.target.dataset.field; if (k) runField(k); if (e.target.dataset.halt != null) { $("#halt").click(); Object.values(fields).forEach((x) => { x.on = false; }); drawFields(); } };
$("#fields").onchange = (e) => { if (e.target.id === "ftier") { ftier = +e.target.value; drawFields(); $("#ftier").focus({ preventScroll: true }); } };

/** Every deck against random others, of all brackets or of one: they are shuffled and dealt into fours, again and again, so that each plays as often.
 *  A bracket with fewer than four decks sits together, and its neighbours take the other seats; they aren't ranked. */
$("#every").onclick = async () => {
  dropOld();
  const me = ++run, n = +$("#games").value, mc = $("#simpilot").value === "" ? null : mcFor(() => true, 12), w = watchRun(n);
  const b = +$("#tier").value, all = b ? inTier(b) : Object.keys(D), fill = all.length < 4 ? ships().filter((s) => Math.abs(D[s].bracket - b) === 1) : [], got = new Map(all.map((s) => [s, [0, 0]])), from = 1 + Math.floor(Math.random() * 1e6);
  let left = [], size = 1, asked = 0, N = 0, last = 0; halted = w.done;
  const next = () => {
    if (all.length < 4) size = mc ? 1 : Math.min(...pool.map((e) => e.batch(10)));
    if (all.length < 4) return [...all, ...shuffled(fill).slice(0, 4 - all.length)];
    // (one size for everything that is dealt together: each deck plays as often)
    if (left.length < 4) { size = mc ? 1 : Math.min(...pool.map((e) => e.batch(10))); const rest = left; left = [...rest, ...shuffled(all.filter((s) => !rest.includes(s)))]; }
    return left.splice(0, 4);
  };
  const draw = (end) => {
    const rows = all.map((s) => { const [won, g] = got.get(s), v = won / (g || 1); return { s, g, v, ...wide(s, spread(won, g)) }; }).sort((a, b) => !a.g - !b.g || b.v - a.v);
    const pct = (x) => Math.min(100, Math.max(0, x / 0.6 * 100));
    $("#oddstitle").textContent = `${end || leads(rows) ? mute(rows[0].s) ? `No win rate for ${short(rows[0].s)}` : `${short(rows[0].s)} wins ${Math.round(100 * rows[0].v)}%` : "No clear leader yet"} ${b ? `in bracket ${b}, ${BR[b].name}` : "against random decks"}`;
    rows.sort(listing);
    redo($("#oddsout"), `<div class="bars">${rows.map((x) => `<div class="bar" style="${col(x.s)}">${face(x.s)}<b>${esc(short(x.s))} ${b ? "" : badge(x.s)}</b>${mute(x.s) ? instead(x.s) : `<output>${x.g ? `${(100 * x.v).toFixed(1)}% <small>±${(100 * x.e).toFixed(1)}</small>` : `–<span class="sr"> no games yet</span>`}</output>
      <div class="track">${x.g ? `<div style="width:${pct(x.v)}%"></div><i style="left:${pct(x.lo)}%;width:${pct(x.hi) - pct(x.lo)}%"></i>` : ""}</div>${x.g ? off(x.s, x.noise) : ""}`}</div>`).join("")}<p class="dim">Dashed line: an even 25%. ${N.toLocaleString("en")} of ${n.toLocaleString("en")} games in random pods${b ? " of this bracket" : ""}, about ${Math.round(rows.reduce((a, x) => a + x.g, 0) / all.length).toLocaleString("en")} for each deck.${fill.length ? ` Only ${all.length} decks are in it: decks of the neighbouring brackets took the other seats.` : ""}</p>${holes(all) ? `<p class="note">${esc(holes(all))}</p>` : ""}</div>`);
  };
  try {
    await Promise.all(pool.map(async (e) => {
      while (asked < n && me === run) {
        const decks = next(), a = asked, k = Math.min(size, n - a); asked += k;
        const r = await e.sim({ decks, seed: from + a, n: k, mc });
        if (me !== run) return;
        decks.forEach((s, i) => { const x = got.get(s); if (!x) return; x[0] += r.games.filter((g) => g[1] === i).length; x[1] += r.games.length; });
        N += r.games.length; w.at(N);
        if (performance.now() - last > 200 && !pressed()) { last = performance.now(); (again = draw)(); }
      }
    }));
    if (me === run) (again = () => draw(true))();
  } catch (e) { toast(e.message); }
  if (me === run) w.done();
};

// ---- decks
let decked = null;
function drawDeck(s) {
  if (!D[s]) return;   // (it is just being changed)
  const d = D[s], info = new Map(cards.map((c) => [c[0], c]));
  redo($("#deckpick"), byTier((k) => `<button data-s="${k}" aria-pressed="${k === s}" style="${col(k)}">${face(k)}${esc(short(k))}</button>`, `<button data-add><i class="plus">+</i>Add a deck</button>`));
  decked = s;
  const gc = new Set(site.brackets.changers), changer = (n) => gc.has(n.split(" // ")[0]), all = [...both(s), ...Object.keys(d.cards)].filter(changer);
  const groups = [["creature", "Creatures"], ["artifact", "Artifacts"], ["enchantment", "Enchantments"], ["instant", "Instants"], ["sorcery", "Sorceries"], ["planeswalker", "Planeswalkers"], ["battle", "Battles"], ["land", "Lands"]];
  const own = Object.entries(d.deal ?? d.cards), gone = d.added ? missing(d) : null, real = own.filter(([n]) => !standsIn(n)), subs = own.filter(([n]) => standsIn(n));
  $("#decklist").innerHTML = `<div class="deckhead" style="--art:url(${img(d.commander, "art_crop")})">${badge(s, true)}<h1>${esc(d.name)}</h1>${d.bracket_why ? `<p>${esc(d.bracket_why)}${all.length ? ` <span class="dim">Game Changers: ${all.map(esc).join(", ")}.</span>` : ""}</p>` : ""}<p class="dim">${esc(lead(s))}. ${d.added ? `${gone.much ? esc(remark(d, short(s), !mute(s))) : `All ${d.size} cards work.`}${d.hollow.length && !mute(s) ? ` <b>${esc(Added.hollow(d))}</b>: the deck plays without its plan.` : ""}${misleads(d) && !mute(s) ? " The lobby and Odds show its win rate all the same." : ""}${d.problems.length ? ` ${d.problems.map((p) => esc(p.text)).join(" ")}` : ""}</p>` : `${own.filter(([n]) => !info.get(n)?.[4]).length} of ${own.length} different cards follow their rules exactly; a line under a card says where the engine differs.</p>`}${mute(s) ? instead(s) : ""}
    <div class="row"><button data-do="play" class="main">Play it</button><button data-do="odds">Its odds</button>${d.added ? `${d.guest ? `<button data-do="keep">Keep this deck</button>` : `<button data-do="edit">Change</button>`}<button data-do="link">Copy link</button>${d.guest ? "" : `<button data-do="remove">Delete</button>`}` : ""}</div></div>${d.added ? Added.choice(d, "deck") : ""}` +
    groups.map(([k, t]) => { const l = real.filter(([n]) => info.get(n)?.[1] === k).sort((a, b) => info.get(a[0])[2] - info.get(b[0])[2] || a[0].localeCompare(b[0])); return l.length ? `<h2>${t} (${l.reduce((a, b) => a + b[1], 0)})</h2><div class="cards">${l.map(([n, c]) => { const x = info.get(n); return `<figure${changer(n) ? ` class="changer"` : ""}><img loading="lazy" src="${img(n)}" alt="${esc(n)}">${changer(n) ? "<em>Game Changer</em>" : ""}${x[7] ? `<em class="blank">Blank</em>` : x[8]?.length ? `<em class="blank">Lacks a line</em>` : ""}${c > 1 || x[4] || x[5] || x[8]?.length ? `<figcaption>${c > 1 ? `<b>${c} copies.</b> ` : ""}${x[8]?.length ? `Works without: ${quoted(x[8])}. ` : ""}${x[4] ? `${x[7] ? "Does nothing, for" : "Differs:"} ${esc(x[4])}. ` : ""}${x[5] ? `The pilot: ${esc(x[5])}.` : ""}</figcaption>` : ""}</figure>`; }).join("")}</div>` : ""; }).join("") +
    (subs.length ? `<h2>Stand-ins (${subs.reduce((a, b) => a + b[1], 0)})</h2><div class="cards">${subs.map(([n, c]) => `<figure><img src="${img(n)}" alt="${esc(n)}">${c > 1 ? `<figcaption><b>${c} copies.</b></figcaption>` : ""}</figure>`).join("")}</div>` : "");
}
$("#deckpick").onclick = (e) => { const b = e.target.closest("button"); if (b) b.dataset.s ? drawDeck(b.dataset.s) : Added.add(); };
$("#decklist").onclick = async (e) => {
  const k = e.target.dataset.do, s = decked; if (!k) return;
  if (k === "play" || k === "odds") {
    if (!pod.includes(s)) { pod[mine] = s; podChanged(); } else mine = pod.indexOf(s);
    store.set("mine", mine);
    if (k === "play") { history.replaceState(null, "", location.pathname); G = null; show("lobby"); drawLobby(); } else { lobbyRun++; dropOld(); against(s); show("odds"); $("#one").scrollIntoView({ block: "start" }); }
  }
  if (k === "edit") Added.edit(s);
  if (k === "keep") { Added.keep(s); drawDeck(s); toast("Kept in this browser"); }
  if (k === "link") { const u = `${location.origin}${location.pathname}#deck=${await Added.packed(s)}`; try { await navigator.clipboard.writeText(u); toast("Link copied: it holds the whole deck"); } catch { prompt("Copy this link:", u); } }
  if (k === "remove" && confirm(`Delete ${D[s].name}? It is only kept in this browser.`)) { Added.remove(s); await decksChanged(null, s); drawDeck(pod[0]); toast("Deleted"); }
};
$("#decklist").addEventListener("change", async (e) => {
  if (e.target.name !== "fill-deck") return;
  const to = e.target.value; $$("#decklist button,#decklist input").forEach((x) => { x.disabled = true; });
  await Added.refill(decked, to); $("#decklist .fill :checked")?.focus({ preventScroll: true }); toast("Changed");
});
/** The decks are others now: the engines start again with them. `old`: the one that was replaced by `s` or is gone; `only`: just the pictures are new. */
async function decksChanged(s, old = null, only = false) {
  if (!boot) return;   // (the page is only starting)
  if (!only) {
    boot.init.decks = [...site.decks, ...Added.files()];
    if (old && old !== s) { pod = pod.map((x) => x === old ? s ?? shuffled(ships().filter((y) => !pod.includes(y)))[0] : x); if (G?.pod.includes(old)) { G = null; history.replaceState(null, "", location.pathname); } if (fd === old) { fd = null; fields = {}; } }
    store.set("pod", pod); run++; halted?.(); lobbyRun++;
    cards = (await Promise.all(pool.map((e) => e.again())))[0].cards;
    // a game at the table: its cards have other numbers now
    if (G) { stop(); try { await fetchGame(); G.i = Math.min(G.i, G.log.length); G.prev = null; G.logged = 0; $("#log").innerHTML = ""; } catch { G = null; } }
    // (results with a deck that is gone: they can’t be drawn anew, so its "Show it anyway" would do nothing)
    if (old && old !== s) { again = null; redo($("#oddsout"), ""); $("#oddstitle").textContent = "Who wins this pod?"; }
    odds = null; oddsDone = false; drawPods(); menus();
  }
  if (!only && s) {
    // (the switch of a deck's page stays under the finger; from the form the deck comes into view, on a phone it is far below the others)
    const top = () => $("#decklist .fill")?.getBoundingClientRect().top, was = $("#decks").hidden ? null : top(), y = scrollY; show("decks"); drawDeck(s); const head = $("#decklist .deckhead");
    if (was != null) { scrollTo(0, y); scrollBy(0, top() - was || 0); } else if (head.getBoundingClientRect().bottom > innerHeight) head.scrollIntoView({ block: "start" });
  } else if (only && !$("#decks").hidden && decked === s) drawDeck(s);
  // decks came or went without anybody here asking for it: from another tab, or late
  if (!s && !old) { if (!$("#lobby").hidden) only ? drawLobby() : lobbyOdds(); if (!$("#decks").hidden) drawDeck(D[decked] ? decked : pod[0]); if (!$("#odds").hidden) drawFields(); }
}

// ---- synergies
let S = null;
function drawWeb(slug) {
  const { themes, cards: tag, lines, clashes } = site.synergy[slug], T = Object.keys(themes), C = Object.keys(tag);
  S = { slug, themes, tag, lines, clashes };
  $("#synergy").style.cssText = col(slug);
  redo($("#synpick"), Object.keys(site.synergy).map((k) => `<button data-s="${k}" aria-pressed="${k === slug}" style="${col(k)}">${face(k)}${esc(short(k))}${badge(k)}</button>`).join(""));
  const all = (c) => [...(tag[c].feeds || []), ...(tag[c].needs || [])];
  // themes on an inner ring, cards on the outer one, each near what it is tied to
  let at = new Map(T.map((t, i) => [t, i / T.length * 2 * Math.PI])), pos;
  const mean = (l) => Math.atan2(l.reduce((a, x) => a + Math.sin(x), 0), l.reduce((a, x) => a + Math.cos(x), 0));
  const even = (l, f) => new Map(l.map((x) => [x, f(x)]).sort((a, b) => a[1] - b[1]).map(([x], i) => [x, (i / l.length) * 2 * Math.PI - Math.PI]));
  for (let k = 0; k < 30; k++) { pos = even(C, (c) => all(c).length ? mean(all(c).map((t) => at.get(t))) : 3.14); at = even(T, (t) => mean(C.filter((c) => all(c).includes(t)).map((c) => pos.get(c)))); }
  const xy = (a, r) => [500 + r * Math.cos(a), 500 + r * Math.sin(a)], tp = new Map(T.map((t, i) => [t, xy(at.get(t), [...at.keys()].indexOf(t) % 2 ? 175 : 310)])), cp = new Map(C.map((c) => [c, xy(pos.get(c), 460)]));
  // the labels push each other apart
  const wide = (t) => themes[t].name.length * 9.6 + 22;
  for (let k = 0; k < 400; k++) for (const [i, s] of T.entries()) for (const t of T.slice(i + 1)) {
    const a = tp.get(s), b = tp.get(t), dx = (wide(s) + wide(t)) / 2 + 12 - Math.abs(a[0] - b[0]), dy = 50 - Math.abs(a[1] - b[1]);
    if (dx <= 0 || dy <= 0) continue;
    const q = dx < dy ? 0 : 1, m = Math.min(dx, dy) / 2 * (a[q] < b[q] ? -1 : 1); a[q] += m; b[q] -= m;
    for (const [z, w] of [[a, wide(s)], [b, wide(t)]]) { const y = z[1] = Math.max(130, Math.min(870, z[1])), h = Math.sqrt(415 ** 2 - (y - 500) ** 2) - w / 2; z[0] = Math.max(500 - h, Math.min(500 + h, z[0])); }
  }
  const edge = (c, t, k) => { const [x, y] = cp.get(c), [u, v] = tp.get(t); return `<path class="${k}" data-c="${esc(c)}" data-t="${t}" d="M${x} ${y}Q${(x + u) / 2 * .85 + 75} ${(y + v) / 2 * .85 + 75} ${u} ${v}"/>`; };
  $("#web").innerHTML = `<defs><clipPath id="round"><circle r="19"/></clipPath></defs>` +
    C.flatMap((c) => [...(tag[c].feeds || []).map((t) => edge(c, t, "feeds")), ...(tag[c].needs || []).map((t) => edge(c, t, "needs"))]).join("") +
    T.map((t) => { const [x, y] = tp.get(t), w = themes[t].name.length * 9.6 + 22; return `<g class="theme" tabindex="0" role="button" data-t="${t}" aria-label="${esc(themes[t].name)}" transform="translate(${x} ${y})"><rect x="${-w / 2}" y="-19" width="${w}" height="38" rx="8"/><text y="6">${esc(themes[t].name)}</text></g>`; }).join("") +
    C.map((c) => { const [x, y] = cp.get(c); return `<g class="card" tabindex="0" role="button" data-c="${esc(c)}" data-card="${esc(c)}" aria-label="${esc(c)}" transform="translate(${x} ${y})"><circle r="21"/><image href="${img(c, "art_crop")}" x="-27" y="-20" width="54" height="40" preserveAspectRatio="xMidYMid slice" clip-path="url(#round)"/><text x="${x > 850 ? 850 - x : x < 150 ? 150 - x : 0}" y="${y > 500 ? -28 : 42}">${esc(c)}</text></g>`; }).join("");
  pick({});
}
const chips = (l) => `<div class="chips">${l.map((c) => `<button data-c="${esc(c)}" data-card="${esc(c)}">${esc(c)}</button>`).join("")}</div>`;
const combo = (l, k, i) => `<button class="combo" data-l="${k}${i}"><span>${l.cards.map((c) => `<i style="${art(c)}"></i>`).join("")}</span><div><b>${l.cards.map((c) => esc(c.split(/, | of the /)[0])).join(" + ")}</b><br>${esc(l.text)}</div></button>`;
/** Shows a card {c}, a theme {t}, a line {l} or everything. */
function pick({ c, t, l }) {
  const { tag, themes, lines, clashes } = S, C = Object.keys(tag), has = (x, k, q) => (tag[x][k] || []).includes(q);
  const onC = new Set(), onT = new Set(), name = new Set(), side = $("#synside"), all = `<button data-all>All synergies</button>`;
  let edge = () => false;
  if (c) {
    const f = tag[c].feeds || [], n = tag[c].needs || [];
    const row = (q, k, head) => { const l = C.filter((x) => x !== c && has(x, k, q)); l.forEach((x) => onC.add(x)); return l.length ? `<section><h3>${head} ${esc(themes[q].name.toLowerCase())}</h3>${chips(l)}</section>` : ""; };
    [...f, ...n].forEach((q) => onT.add(q)); onC.add(c); name.add(c);
    edge = (e) => e.c === c || (f.includes(e.t) && has(e.c, "needs", e.t) && e.k === "needs") || (n.includes(e.t) && has(e.c, "feeds", e.t) && e.k === "feeds");
    const rel = (L, k) => L.map((x, i) => x.cards.includes(c) ? combo(x, k, i) : "").join("");
    const lin = rel(lines, "l"), cla = rel(clashes, "x");
    const rows = [...n.map((q) => row(q, "feeds", "Helped by:")), ...f.map((q) => row(q, "needs", "Helps those that want:"))].join("");
    side.innerHTML = `<div class="top"><img src="${img(c)}" alt="${esc(c)}"><div><h2>${esc(c)}</h2><p>${onC.size - 1 ? `Works with ${onC.size - 1} of the deck's cards.` : "Works on its own; nothing in the deck builds on it."}</p>${all}</div></div>${lin ? `<section><h3>Together</h3>${lin}</section>` : ""}${cla ? `<section><h3>In each other's way</h3>${cla}</section>` : ""}${rows}`;
  } else if (t) {
    const f = C.filter((x) => has(x, "feeds", t)), n = C.filter((x) => has(x, "needs", t));
    onT.add(t); [...f, ...n].forEach((x) => onC.add(x)); edge = (e) => e.t === t;
    side.innerHTML = `<h2>${esc(themes[t].name)}</h2><p>${esc(themes[t].why)}</p><section><h3>${f.length} bring it</h3>${chips(f)}</section><section><h3>${n.length} want it</h3>${chips(n)}</section><div>${all}</div>`;
  } else {
    if (l) { const x = (l[0] === "l" ? lines : clashes)[+l.slice(1)]; x.cards.forEach((y) => { onC.add(y); name.add(y); [...(tag[y].feeds || []), ...(tag[y].needs || [])].forEach((q) => { if (x.cards.filter((z) => has(z, "feeds", q) || has(z, "needs", q)).length > 1) onT.add(q); }); }); edge = (e) => onC.has(e.c) && onT.has(e.t); }
    if (!l) side.innerHTML = `<h2>What works together in ${esc(D[S.slug].name)}</h2><p>Cards sit around the edge, what ties them together in the middle. A coloured line: the card wants it. A pale line: the card brings it. Pick a card or a theme.</p>
      <section><h3>Lines to look for</h3>${lines.map((x, i) => combo(x, "l", i)).join("")}</section><section><h3>In each other's way</h3>${clashes.map((x, i) => combo(x, "x", i)).join("")}</section>`;
  }
  $("#web").classList.toggle("picked", !!(c || t || l));
  $$("#web .card").filter((e) => name.has(e.dataset.c)).forEach((e) => { const f = document.activeElement === e; $("#web").append(e); if (f) e.focus({ preventScroll: true }); });
  $$("#web .card").forEach((e) => { e.classList.toggle("on", onC.has(e.dataset.c)); e.classList.toggle("name", name.has(e.dataset.c)); e.classList.toggle("sel", e.dataset.c === c); });
  $$("#web .theme").forEach((e) => { e.classList.toggle("on", onT.has(e.dataset.t)); e.classList.toggle("sel", e.dataset.t === t); });
  $$("#web path").forEach((e) => e.classList.toggle("on", edge({ c: e.dataset.c, t: e.dataset.t, k: e.classList[0] })));
}
$("#synpick").onclick = (e) => { const b = e.target.closest("button"); if (b) drawWeb(b.dataset.s); };
$("#web").onclick = (e) => { const g = e.target.closest("g"); pick(g ? { ...g.dataset } : {}); };
$("#web").onkeydown = (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); $("#web").onclick(e); } };
$("#synside").onclick = (e) => { const b = e.target.closest("button"); if (b) pick(b.dataset.all != null ? {} : { ...b.dataset }); };

// ---- sections
function show(v) {
  for (const m of $$(".view")) m.hidden = m.id !== v;
  const tab = v === "lobby" ? "table" : v === "add" ? "decks" : v;
  $$("nav button").forEach((b) => b.dataset.tab === tab ? b.setAttribute("aria-current", "page") : b.removeAttribute("aria-current"));
  document.body.classList.toggle("playing", v === "table");
  if (v !== "table") { stop(); scrollTo(0, 0); }
}
$("nav").onclick = (e) => {
  const t = e.target.dataset.tab; if (!t) return;
  if (t === "table") { paint(G ? G.pod : pod); show(G ? "table" : "lobby"); if (G) render(); else oddsDone ? drawLobby() : lobbyOdds(); }
  if (t === "odds") { paint(pod); show("odds"); drawFields(); if (!$("#oddsout").innerHTML) runPod(); }
  if (t === "synergy") { show("synergy"); if (!S) drawWeb(pod.find((s) => site.synergy[s]) || Object.keys(site.synergy)[0]); }
  if (t === "decks") { show("decks"); if (!$("#decklist").innerHTML || !D[decked]) drawDeck(pod[0]); }
};

// a deck's link opened where the page is already
addEventListener("hashchange", () => { if (/[#&]deck=/.test(location.hash)) location.reload(); });

// ---- start
const shortOf = (d) => [d.commander, d.partner].filter(Boolean).map((n) => n.split(/, | of /)[0]).join(" & ").replace(/^Ghoulcaller /, "");
let boot;
/** The choices that depend on which decks there are. */
function menus() {
  const each = tiers().filter((b) => b && inTier(b, ships()).length).map((b) => `<option value="${b}">bracket ${b}, ${BR[b].name}</option>`).join(""), was = $("#from").value || store.get("from", ""), tier = $("#tier").value;
  $("#from").innerHTML = `<option value="">any bracket</option><option value="precon">the precons</option><option value="playgroup">the playgroup</option>${added().length ? `<option value="added">your decks</option>` : ""}<option value="one">one bracket</option><option value="near">neighbouring brackets</option>${each}`;
  $("#from").value = was; if ($("#from").selectedIndex < 0) $("#from").value = "";
  $("#tier").innerHTML = `<option value="">every bracket</option>${each}`; $("#tier").value = tier; if ($("#tier").selectedIndex < 0) $("#tier").value = "";
}
try {
  const [s, b] = await Promise.all([fetch("site.json" + V).then((r) => r.json()), fetch("engine.wasm" + V).then((r) => { if (!r.ok) throw new Error(`engine: ${r.status}`); return r.arrayBuffer(); })]);
  site = s; oracle = JSON.parse(s.oracle); BR = Object.fromEntries(s.brackets.brackets.map((b) => [b.n, b]));
  for (const [slug, text] of s.decks) {
    const d = JSON.parse(text), cost = oracle[d.commander].cost + (d.partner ? oracle[d.partner].cost : "");
    D[slug] = { ...d, slug, short: shortOf(d), colors: [...new Set(cost.match(/[WUBRG]/g) || ["W"])].map((c) => COLOR[c]) };
  }
  const h = new URLSearchParams(location.hash.slice(1)), links = (h.get("with") || "").split(".").filter(Boolean).slice(0, 4);
  const [a, deck] = await Promise.all([import("./added.js" + V), import("./deck.js" + V)]);
  ({ misleads, margin, missing, doubt, remark, standsIn } = deck);
  Added = a.makeAdded({ bare, anyway, pips, $, esc, store, D, site, oracle, deck, COLOR, BR, tile, pack, unpack, toast, shortOf, changed: decksChanged, open: (v, s) => { if (v === "decks" && s) drawDeck(s); show(v); if (v === "lobby") oddsDone ? drawLobby() : lobbyOdds(); } });
  if (links.length || store.get("decks", []).length) try { await Added.restore(links); } catch (e) { toast(`Your own decks didn’t load: ${e.message}`); }
  const want = h.get("pod")?.split(",");
  if (want?.length === 4 && want.every((x) => D[x])) pod = want;
  if (!Array.isArray(pod) || pod.length !== 4 || !pod.every((x) => D[x])) pod = Object.keys(D).slice(0, 4);
  seed = parseInt(h.get("seed")) || 1 + Math.floor(Math.random() * 999999);
  boot = { mod: await WebAssembly.compile(b), init: { oracle: s.oracle, maps: s.maps, decks: [...s.decks, ...Added.files()] } };
  menus();
  $("#from").onchange = (e) => store.set("from", e.target.value);
  $("#tier").onchange = (e) => { $("#every").textContent = e.target.value ? "Rank decks" : "Rank all decks"; };
  $("#tiers").innerHTML = `<summary>What the brackets mean</summary><dl>${s.brackets.brackets.map((b) => `<dt class="tier">${tile(b.n)}${b.name}</dt><dd>${esc(b.about)}</dd>`).join("")}</dl><p class="dim">They describe what kind of game to expect; decks of neighbouring brackets can play together. Each deck here has its place by its cards, its combos, how it plays and how it does in thousands of simulated games; where its owner has named a bracket, that one counts. Game Changers are a list of especially strong cards.</p><p class="dim">A combo of two cards that is meant as a way to win belongs in bracket 4. Every nonland card it can’t do without counts, mana rocks too: Brago with Strionic Resonator also needs a Sol Ring or the like, so it is no combo of two cards. We count the commander as one of the cards; the official text doesn’t say.</p><p class="dim"> From <a href="${esc(s.brackets.source.url)}">${esc(s.brackets.source.title)}</a>, ${esc(s.brackets.source.date)}.</p>`;
  drawPods();
  $("#seats").innerHTML = "";
  pool = Array.from({ length: Math.max(1, Math.min(6, (navigator.hardwareConcurrency || 4) - 1)) }, () => new Engine(boot));
  cards = (await pool[0].ready).cards;
  let shared = null; if (h.get("deck")) try { shared = await Added.offer(h.get("deck")); history.replaceState(null, "", location.pathname); } catch { toast("The deck in this link can’t be read"); h.delete("deck"); }
  if (!h.get("deck")) { show("lobby"); want ? drawLobby() : lobbyOdds(); } else if (shared) { show("decks"); drawDeck(shared); }
  $("#pilot").value = store.get("pilot", ""); $("#pilot").onchange = (e) => store.set("pilot", e.target.value);
  gameCounts();
  const m = h.get("mc"), r12 = h.get("r");
  if (want && !want.every((x) => D[x])) toast("This link has a deck that isn’t here: another pod instead");
  else if (want) {
    const k = parseInt(h.get("seat"));
    let saved = null;
    if (h.get("moves")) try { saved = await unpack(h.get("moves")); } catch { toast("The moves in this link can't be read: here is the start of the game"); }
    if (saved && saved.v !== V.slice(3)) { saved.t = []; toast("This game was played on another version of the page: it may go differently from here"); }
    deal({ saved, seat: k >= 0 && k < 4 ? k : null, mc: /^[01]{4}$/.test(m) && m !== "0000" ? mcFor((i) => m[i] === "1", r12 === "12" ? 12 : 24) : null });
  }
} catch (e) {
  $("#oddsnote").textContent = `The engine didn't load: ${e.message}`;
}
