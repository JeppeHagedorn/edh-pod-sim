// Pod Sim: the page around the engine. All rules and decisions come from the engine (worker.js -> src/web.rs).
const $ = (s, e = document) => e.querySelector(s), $$ = (s, e = document) => [...e.querySelectorAll(s)];
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const store = {
  get: (k, d) => { try { return JSON.parse(localStorage.getItem("podsim." + k)) ?? d; } catch { return d; } },
  set: (k, v) => { try { localStorage.setItem("podsim." + k, JSON.stringify(v)); } catch { /* private window */ } },
};
const COLOR = { W: "white", U: "blue", B: "black", R: "red", G: "green" };
let site, cards, pool = [], D = {};
let pod = store.get("pod", null), seed = 1, G = null;

// ---- engine
class Engine {
  constructor(boot) {
    this.w = new Worker("worker.js"); this.wait = new Map(); this.n = 0;
    this.w.onmessage = ({ data }) => { const p = this.wait.get(data.id); this.wait.delete(data.id); data.err ? p[1](new Error(data.err)) : p[0](data.out); };
    this.ready = this.send({ boot });
  }
  send(m) { return new Promise((a, b) => { this.wait.set(++this.n, [a, b]); this.w.postMessage({ id: this.n, ...m }); }); }
  ask(req) { return this.send({ req }); }
}
/** Plays n games spread over the workers; `tick(games so far)` as they come in. `alive()` false stops it. */
async function simulate(decks, from, n, tick, alive = () => true) {
  const all = [], size = Math.max(10, Math.min(100, Math.ceil(n / 40)));
  let k = 0;
  await Promise.all(pool.map(async (e) => {
    while (k < n && alive()) {
      const a = k; k += size;
      const r = await e.ask({ sim: { decks, seed: from + a, n: Math.min(size, n - a) } });
      all.push(...r.games);
      if (alive()) tick(all);
    }
  }));
  return all;
}
const share = (games, i) => games.filter((g) => g[1] === i).length / (games.length || 1);

// ---- cards
const img = (name, kind = "normal") => {
  const id = site.images[name]?.[0];
  return id ? `https://cards.scryfall.io/${kind}/front/${id[0]}/${id[1]}/${id}.jpg` : "";
};
const art = (name) => `background-image:url(${img(name, "art_crop")})`;
const short = (slug) => D[slug].short;
const face = (slug) => `<img src="${img(D[slug].commander, "art_crop")}" alt="">`;
const col = (slug) => `--c:var(--${D[slug].color})`;
const cname = (i) => cards[i][0];

const zoom = $("#zoom");
function showZoom(name, x, y) {
  const u = img(name); if (!u) return;
  zoom.src = u; zoom.hidden = false;
  const w = Math.min(300, innerWidth * .44), h = w * 1.394;
  zoom.style.left = `${x + 24 + w > innerWidth ? Math.max(8, x - w - 24) : x + 24}px`;
  zoom.style.top = `${Math.max(8, Math.min(y - h / 2, innerHeight - h - 8))}px`;
}
addEventListener("pointermove", (e) => {
  if (e.pointerType === "touch") return;
  const c = e.target.closest?.("[data-card]");
  if (c) showZoom(c.dataset.card, e.clientX, e.clientY); else zoom.hidden = true;
});
addEventListener("pointerdown", () => { zoom.hidden = true; });
const dlg = $("#dlg");
dlg.addEventListener("click", (e) => { if (e.target === dlg || e.target.closest(".close")) dlg.close(); });
const head = (t) => `<div class="head"><h2>${esc(t)}</h2><button class="close">Close</button></div>`;
function showCards(title, names) {
  dlg.innerHTML = head(title) + (names.length ? `<div class="cards">${names.map((n) => `<figure><img loading="lazy" src="${img(n)}" alt="${esc(n)}"></figure>`).join("")}</div>` : `<p class="dim">No cards here.</p>`);
  dlg.showModal();
}
let toastT; const toast = (t) => { const e = $("#toast"); e.textContent = t; e.classList.add("on"); clearTimeout(toastT); toastT = setTimeout(() => e.classList.remove("on"), 2200); };

// ---- lobby
let odds = null, lobbyRun = 0;
const purse = () => { $("#purse").textContent = `${store.get("purse", 1000).toLocaleString("en")} points`; };
function drawLobby() {
  $("#seats").innerHTML = pod.map((s, i) => `<section class="seat" style="${col(s)};${art(D[s].commander)}">
    <button class="swap" data-swap="${i}">Change</button>
    <div><h2>${esc(D[s].commander)}</h2><span>${esc(D[s].name)}</span>
    <span class="odds">${odds ? Math.round(100 * odds[i]) + "%" : "…"} <small>to win</small></span>
    <span class="two"><button data-back="${i}">Back it</button><button data-sit="${i}">Play it</button></span></div></section>`).join("");
  $("#seed").value = seed;
  purse();
}
async function lobbyOdds() {
  const me = ++lobbyRun; odds = null; drawLobby();
  const n = 400, on = () => me === lobbyRun;
  const show = (g) => { odds = pod.map((_, i) => share(g, i)); $$(".odds").forEach((e, i) => { e.firstChild.data = `${Math.round(100 * odds[i])}% `; }); $("#oddsnote").textContent = `Odds from ${g.length} quick games`; };
  try { await simulate([...pod], 700000, n, show, on); } catch (e) { toast(e.message); }
}
$("#seats").addEventListener("click", (e) => {
  const d = e.target.dataset;
  if (d.swap) pickDeck((s) => { pod[+d.swap] = s; podChanged(); });
  if (d.back) deal({ back: +d.back });
  if (d.sit) deal({ seat: +d.sit });
});
function pickDeck(then) {
  dlg.innerHTML = head("Choose a deck") + `<div class="picks">${Object.keys(D).map((s) => `<button data-s="${s}" style="${art(D[s].commander)}">${esc(D[s].commander)}</button>`).join("")}</div>`;
  $(".picks", dlg).onclick = (e) => { const s = e.target.dataset.s; if (s) { dlg.close(); then(s); } };
  dlg.showModal();
}
function podChanged() { store.set("pod", pod); lobbyOdds(); drawPods(); }
$("#shuffle").onclick = () => { pod = Object.keys(D).sort(() => Math.random() - .5).slice(0, 4); newSeed(); podChanged(); };
const newSeed = () => { seed = 1 + Math.floor(Math.random() * 999999); $("#seed").value = seed; };
$("#seed").onchange = (e) => { seed = Math.max(1, Math.min(4e9, parseInt(e.target.value) || 1)); e.target.value = seed; };
$("#deal").onclick = () => deal({});

// ---- a game at the table
const SPEED = [2.4, 1.5, 1, .5, .2];
async function deal({ back = null, seat = null, at = 0 }) {
  stop();
  G = { pod: [...pod], seed, seat, back, moves: [], log: [], snaps: [], i: 0, ask: null, winner: null, odds: odds ? [...odds] : null };
  try { await fetchGame(); } catch (e) { return toast(e.message); }
  location.hash = `pod=${G.pod}&seed=${seed}${seat === null ? "" : `&seat=${seat}`}`;
  show("table");
  G.i = Math.min(at, G.log.length); G.logged = 0; $("#log").innerHTML = "";
  render(); play();
}
async function fetchGame(from = 0) {
  const r = await pool[0].ask({ game: { decks: G.pod, seed: G.seed, seat: G.seat, moves: G.moves, from } });
  if (!from) { G.snaps = [r.first]; G.log = []; }
  G.log.length = r.from; G.snaps.length = r.from + 1;
  G.log.push(...r.log); G.snaps.push(...r.snaps);
  Object.assign(G, { seats: r.seats, names: r.names, me: r.human, ask: r.ask, winner: r.winner, done: !r.ask });
  G.slug = r.seats.map((k) => G.pod[k]);
  G.label = G.slug.map((s, p) => short(s) + (G.slug.filter((x) => x === s).length > 1 ? ` ${p + 1}` : ""));
  // the names worth linking in the log, longest first
  const n = [...new Set(G.slug.flatMap((s) => [...Object.keys(D[s].cards), D[s].commander]).concat(cards.filter((c) => c[3]).map((c) => c[0])))].filter((x) => x.length > 3);
  G.re = new RegExp(`P([1-4]) (?:${Object.keys(D).join("|")})|(${n.sort((a, b) => b.length - a.length).map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|")})`, "g");
}
const who = (p) => `<span class="p" style="${col(G.slug[p])}">${esc(G.label[p])}</span>`;
function line(s) {
  const t = s.match(/^== turn (\d+) \(round (\d+)\) P(\d)/);
  if (t) return { cls: "turn", html: `Round ${t[2]}: ${who(t[3] - 1)}`, turn: true, wait: 700 };
  if (/^\s*hand:/.test(s)) return null;
  const pad = s.match(/^ */)[0].length;
  s = s.replace(/\*{3} ?/g, "");
  let out = "", last = 0;
  for (const m of s.matchAll(G.re)) {
    out += esc(s.slice(last, m.index)); last = m.index + m[0].length;
    out += m[1] ? who(m[1] - 1) : `<span class="c" data-card="${esc(m[2])}">${esc(m[2])}</span>`;
  }
  out = (out + esc(s.slice(last))).trim();
  const act = /^\s*(cast|attack|activate|equip|cycle|land:)/.test(s);
  return { cls: pad >= 4 ? "sub" : act ? "big" : "", html: out[0].toUpperCase() + out.slice(1), wait: /^\s*cast/.test(s) ? 1000 : act ? 650 : 480 };
}

let timer = null, playing = false;
function stop() { playing = false; clearTimeout(timer); $("#play").textContent = "Play"; }
function play() {
  if (G.i >= G.log.length) { render(); return; }
  playing = true; $("#play").textContent = "Pause";
  const tick = () => {
    if (!playing) return;
    step(1);
    if (G.i >= G.log.length) return stop();
    timer = setTimeout(tick, (line(G.log[G.i - 1])?.wait ?? 0) * SPEED[$("#speed").value]);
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
    const k = m[6] >= 0 || m[7] ? m[0] : [m[1], m[3], m[4], m[5], m[8], m[9]].join();
    group.has(k) ? group.get(k).push(m) : group.set(k, [m]);
  }
  return [...group.values()].map((g) => {
    const m = g[0], n = cname(m[1]), to = m[7] && s.bf.find((x) => x[0] === m[7]);
    const mark = g.length > 1 ? `×${g.length}` : m[9] ? `${m[9]}●` : m[8] ? `${m[8] > 0 ? "+" : ""}${m[8]}` : "";
    return `<button class="perm${m[3] ? " tapped" : ""}${m[6] >= 0 ? " attack" : ""}${old.has(m[0]) ? "" : " new"}" data-card="${esc(n)}" data-id="${m[0]}"${m[6] >= 0 ? ` data-to="${m[6]}"` : ""} style="${art(n)}" aria-label="${esc(n)}${m[3] ? ", tapped" : ""}">
      <em>${to ? `on ${esc(cname(to[1]))}` : esc(n)}</em>${m[10] ? `<u>${m[4]}/${m[5]}</u>` : ""}${mark ? `<s>${mark}</s>` : ""}</button>`;
  }).join("");
}
function mat(s, p) {
  const q = s.pl[p], was = G.prev?.pl[p].life ?? q.life, d = q.life - was, mine = s.bf.filter((m) => m[2] === p);
  const land = (m) => cards[m[1]][1] === "land" && !m[10];
  const c = mine.filter((m) => m[10]), o = mine.filter((m) => !m[10] && !land(m)), l = mine.filter(land);
  const hide = G.me != null && p !== G.me && !G.done;
  return `<section class="mat${s.active === p ? " active" : ""}${q.alive ? "" : " dead"}${c.length + o.length > 12 ? " full" : ""}" style="${col(G.slug[p])}" data-p="${p}">
    <div class="who">${face(G.slug[p])}<div><b>${esc(G.label[p])}</b><span>${!q.alive ? "out" : p === G.me ? "you" : s.monarch === p ? "monarch" : q.cmd ? "commander ready" : ""}</span></div>
    <div class="zones"><button data-zone="hand"${hide ? " disabled" : ""}>Hand ${q.hand.length}</button><button data-zone="gy">Grave ${q.gy.length}</button></div>
    <div class="life">${Math.max(q.life, -99)}${d ? `<i class="${d > 0 ? "up" : "down"}">${d > 0 ? "+" : "−"}${Math.abs(d)}</i>` : ""}</div></div>
    <div class="field">${c.length ? `<div class="line">${tiles(s, c)}</div>` : ""}${o.length ? `<div class="line">${tiles(s, o)}</div>` : ""}${l.length ? `<div class="line lands">${tiles(s, l)}</div>` : ""}</div></section>`;
}
function render() {
  const s = G.snaps[G.i], end = G.i >= G.log.length;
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
  drawArrows(); drawLog(); drawLives(); drawDock(s, end);
  const over = end && G.done;
  $("#end").hidden = !over || G.peek;
  if (over && !G.peek) drawEnd(s);
}
function drawArrows() {
  const box = $("#felt").getBoundingClientRect();
  $("#arrows").innerHTML = $$("#mats [data-to]").map((a) => {
    const f = a.getBoundingClientRect(), t = $(`.mat[data-p="${a.dataset.to}"] .life`).getBoundingClientRect();
    const [x, y, u, v] = [f.x + f.width / 2 - box.x, f.y + f.height / 2 - box.y, t.x - 4 - box.x, t.y + t.height / 2 - box.y];
    const mx = (x + u) / 2 + (v - y) * .08, my = (y + v) / 2 - (u - x) * .06;
    return `<path d="M${x} ${y}Q${mx} ${my} ${u} ${v}" fill="none" stroke="#ffd27a" stroke-width="3" stroke-linecap="round" opacity=".85"/><circle cx="${u}" cy="${v}" r="7" fill="#ffd27a"/>`;
  }).join("");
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
    out += `<path d="${d}" fill="none" style="stroke:var(--${D[G.slug[p]].color})" stroke-width="2"/>`;
  }
  svg.innerHTML = out + `<line x1="${x(G.i)}" x2="${x(G.i)}" y1="0" y2="${h}" stroke="#ffd27a" stroke-width="2"/>`;
  svg.setAttribute("aria-valuenow", G.i); svg.setAttribute("aria-valuemax", n); svg.setAttribute("aria-valuemin", 0);
}
{
  const svg = $("#lives"), to = (e) => { const r = svg.getBoundingClientRect(); stop(); go(Math.round((e.clientX - r.x - 6) / (r.width - 12) * G.log.length)); };
  svg.onpointerdown = (e) => { svg.setPointerCapture(e.pointerId); to(e); };
  svg.onpointermove = (e) => { if (svg.hasPointerCapture(e.pointerId)) to(e); };
}
// "Go to combat" turns into "End turn" in the same place: a double tap must not press both
$("#dock").addEventListener("click", (e) => { if (G?.ask && performance.now() - G.askedAt < 300) e.stopPropagation(); }, true);
$("#mats").addEventListener("pointerdown", (e) => { if (e.pointerType === "mouse" && e.target.closest("button")) stop(); });
$("#mats").addEventListener("click", (e) => {
  const z = e.target.closest("[data-zone]"), c = e.target.closest(".perm");
  if (z) {
    const p = +z.closest(".mat").dataset.p, s = G.snaps[G.i];
    stop(); showCards(`${G.label[p]}'s ${z.dataset.zone === "hand" ? "hand" : "graveyard"}`, s.pl[p][z.dataset.zone].map(cname));
  } else if (c) { stop(); showCards(c.dataset.card, [c.dataset.card]); }
});

// ---- your decisions
function drawDock(s, end) {
  const el = $("#dock"), p = G.me ?? s.active;
  if (G.me == null || !end || !G.ask) {
    const h = s.pl[p].hand;
    el.onclick = null;
    const html = `<div class="ask" style="flex:0 0 auto;min-width:0"><h3>${G.me == null ? `${esc(G.label[p])}'s hand` : "Your hand"}</h3>${G.me != null && !end ? `<button id="skip">Skip to my move</button>` : ""}</div><div class="hand">${h.map((c) => `<img src="${img(cname(c), "small")}" alt="${esc(cname(c))}" data-card="${esc(cname(c))}">`).join("")}</div>`;
    if (el.html !== html) { el.innerHTML = html; el.html = html; }
    return;
  }
  el.html = "";
  if (G.asked !== G.ask) { G.asked = G.ask; G.askedAt = performance.now(); }
  ({ main: askMain, attack: askAttack, block: askBlock })[G.ask.ask](el, s);
  const u = $("#undo", el); if (u) { u.disabled = !G.moves.length; u.onclick = undo; }
}
$("#dock").addEventListener("click", (e) => { if (e.target.id === "skip") { stop(); go(G.log.length); } });
async function move(m) {
  if (G.busy) return; G.busy = true;
  const from = G.log.length;
  G.moves.push(m);
  try { await fetchGame(from); G.peek = false; play(); } catch (e) { G.moves.pop(); toast(e.message); } finally { G.busy = false; }
}
async function undo() {
  if (G.busy || !G.moves.length) return; G.busy = true;
  G.moves.pop();
  try { await fetchGame(); G.logged = 0; $("#log").innerHTML = ""; G.prev = null; go(G.log.length); } catch (e) { toast(e.message); } finally { G.busy = false; }
}
function askMain(el, s) {
  const a = G.ask, ch = a.choices.map((c, i) => ({ ...c, i })), hand = s.pl[G.me].hand;
  const mine = (c) => (c.kind === "land" || c.kind === "cast" || c.kind === "cycle") && !/command zone|from exile|graveyard|top of/.test(c.how);
  const label = (c) => c.kind === "pass" ? (a.second ? "End turn" : "Go to combat") : `${c.kind === "land" ? "Play " : c.kind === "cycle" ? "Cycle " : c.kind === "ability" ? "Use " : ""}${cname(c.card)}${c.how ? ` (${c.how})` : ""}${c.cost ? ` for ${c.cost}` : ""}`;
  const btn = (c) => `<button data-i="${c.i}"${c.card != null ? ` data-card="${esc(cname(c.card))}"` : ""} class="${c.kind === "pass" ? "main" : ""}${c.i === a.hint ? " hinted" : ""}">${esc(label(c))}</button>`;
  const rest = ch.filter((c) => c.kind !== "pass" && !mine(c));
  el.innerHTML = `<div class="hand">${hand.map((c) => { const o = ch.filter((x) => x.card === c && mine(x)); return `<button data-hand="${c}" class="${o.length ? "can" : ""}" data-card="${esc(cname(c))}" aria-label="${esc(cname(c))}"><img src="${img(cname(c), "small")}" alt=""></button>`; }).join("")}</div>
    <div class="ask"><h3>${a.second ? "After combat" : "Your main phase"}</h3><div class="row">${btn(ch[0])}${ch[a.hint].kind !== "pass" && mine(ch[a.hint]) ? btn(ch[a.hint]) : ""}<button id="undo">Undo</button></div>${rest.length ? `<div class="row">${rest.map(btn).join("")}</div>` : ""}</div>`;
  el.onclick = (e) => {
    const b = e.target.closest("button"); if (!b || !G.ask) return;
    if (b.dataset.i) return move({ act: +b.dataset.i });
    if (b.dataset.hand) {
      const o = ch.filter((x) => x.card === +b.dataset.hand && mine(x));
      if (o.length === 1) move({ act: o[0].i });
      else if (o.length) {
        dlg.innerHTML = head(cname(o[0].card)) + `<div class="opts">${o.map(btn).join("")}</div>`;
        $(".opts", dlg).onclick = (x) => { const i = x.target.dataset.i; if (i) { dlg.close(); move({ act: +i }); } };
        dlg.showModal();
      }
    }
  };
}
function askAttack(el, s) {
  const a = G.ask; const to = G.to ??= new Map();
  const tile = (id) => tiles(s, s.bf.filter((m) => m[0] === id));
  const draw = () => {
    const x0 = $(".plan", el)?.scrollLeft || 0;
    el.innerHTML = `<div class="ask" style="flex:0 0 auto"><h3>Who attacks whom?</h3><div class="row"><button class="main" id="ok">${to.size ? `Attack with ${to.size}` : "No attack"}</button><button id="plan">Pilot's plan</button><button id="undo">Undo</button></div>
      <div class="row">${a.opps.map((q) => `<button data-all="${q}">All at ${esc(G.label[q])}</button>`).join("")}</div></div>
      <div class="plan">${a.can.map((id) => `<div>${tile(id)}<div class="to">${a.opps.map((q) => `<button data-id="${id}" data-q="${q}" class="${to.get(id) === q ? "on" : ""}" style="${art(D[G.slug[q]].commander)}" aria-label="Attack ${esc(G.label[q])}" title="${esc(G.label[q])}"></button>`).join("")}</div></div>`).join("")}</div>`;
    $(".plan", el).scrollLeft = x0;
    $("#undo", el).onclick = () => { G.to = null; undo(); };
  };
  draw();
  el.onclick = (e) => {
    const b = e.target.closest("button"); if (!b) return;
    if (b.id === "ok") { G.to = null; return move({ attack: [...to] }); }
    if (b.id === "plan") { to.clear(); a.hint.forEach(([i, q]) => to.set(i, q)); }
    else if (b.dataset.all) { const q = +b.dataset.all, all = a.can.every((i) => to.get(i) === q); a.can.forEach((i) => all ? to.delete(i) : to.set(i, q)); }
    else if (b.dataset.q) { const i = +b.dataset.id, q = +b.dataset.q; to.get(i) === q ? to.delete(i) : to.set(i, q); }
    else return;
    draw();
  };
}
function askBlock(el, s) {
  const a = G.ask, by = G.to ??= new Map(), m = (id) => s.bf.find((x) => x[0] === id);
  const nm = (id) => `${cname(m(id)[1])} ${m(id)[4]}/${m(id)[5]}`;
  const draw = () => {
    const x0 = $(".plan", el)?.scrollLeft || 0;
    const through = a.attackers.filter(([x]) => ![...by.values()].includes(x)).reduce((n, [x]) => n + Math.max(m(x)[4], 0), 0);
    el.innerHTML = `<div class="ask" style="flex:0 0 auto"><h3>You are attacked</h3><p>${through} unblocked damage${through >= s.pl[G.me].life ? ", which kills you" : ""}.</p><div class="row"><button class="main" id="ok">${by.size ? "Block" : "No blocks"}</button><button id="plan">Pilot's plan</button><button id="undo">Undo</button></div></div>
      <div class="plan">${a.attackers.map(([x, can]) => `<div>${tiles(s, [m(x)])}<div class="to">${can.length ? can.map((b) => `<button class="wide${by.get(b) === x ? " on" : ""}" data-b="${b}" data-x="${x}" data-card="${esc(cname(m(b)[1]))}">${esc(nm(b))}</button>`).join("") : `<span class="dim">can't be blocked</span>`}</div></div>`).join("")}</div>`;
    $(".plan", el).scrollLeft = x0;
    $("#undo", el).onclick = () => { G.to = null; undo(); };
  };
  draw();
  el.onclick = (e) => {
    const b = e.target.closest("button"); if (!b) return;
    if (b.id === "ok") { G.to = null; return move({ block: [...by] }); }
    if (b.id === "plan") { by.clear(); a.hint.forEach(([i, x]) => by.set(i, x)); }
    else if (b.dataset.b) { const i = +b.dataset.b, x = +b.dataset.x; by.get(i) === x ? by.delete(i) : by.set(i, x); }
    else return;
    draw();
  };
}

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
      <div class="row"><button id="again" class="main">New game</button><button id="look">See the final table</button></div>`;
  }
  $("#again").onclick = () => { newSeed(); leave(); };
  if ($("#look")) $("#look").onclick = () => { G.peek = true; el.hidden = true; };
}
const leave = () => { stop(); history.replaceState(null, "", location.pathname); G = null; show("lobby"); drawLobby(); };
$("#leave").onclick = $("#leave2").onclick = leave;
$("#share2").onclick = () => $("#share").click();
$("#home").onclick = (e) => { e.preventDefault(); leave(); };
$("#share").onclick = async () => { try { await navigator.clipboard.writeText(location.href); toast("Link copied"); } catch { toast(location.href); } };
$("#play").onclick = () => { if (playing) stop(); else { if (G.i >= G.log.length && G.done) { G.peek = false; G.i = 0; G.logged = 0; $("#log").innerHTML = ""; } play(); } };
$("#prev").onclick = () => { stop(); step(-1); }; $("#next").onclick = () => { stop(); step(1); };
$("#prevturn").onclick = () => turnStep(-1); $("#nextturn").onclick = () => turnStep(1);
$("#speed").value = store.get("speed", 2); $("#speed").oninput = (e) => store.set("speed", +e.target.value);
addEventListener("keydown", (e) => {
  if (!G || $("#table").hidden || dlg.open || /INPUT|SELECT/.test(e.target.tagName)) return;
  if (e.key === "ArrowRight") e.shiftKey ? turnStep(1) : $("#next").click();
  else if (e.key === "ArrowLeft") e.shiftKey ? turnStep(-1) : $("#prev").click();
  else if (e.key === " " && e.target.tagName !== "BUTTON") $("#play").click(); else return;
  e.preventDefault();
});
addEventListener("resize", () => { if (G && !$("#table").hidden) { drawArrows(); drawLives(); } });

// ---- odds
let run = 0;
function drawPods() {
  $("#oddspod").innerHTML = pod.map((s, i) => `<button data-i="${i}" style="${col(s)}">${face(s)}${esc(short(s))}</button>`).join("");
}
$("#oddspod").onclick = (e) => { const b = e.target.closest("button"); if (b) pickDeck((s) => { pod[+b.dataset.i] = s; podChanged(); runPod(); }); };
async function runPod() {
  const me = ++run, p = [...pod], n = +$("#games").value, from = 1 + Math.floor(Math.random() * 1e6);
  const lab = p.map((s, i) => short(s) + (p.filter((x) => x === s).length > 1 ? ` ${i + 1}` : ""));
  const draw = (g) => {
    const N = g.length, rows = p.map((s, i) => { const w = share(g, i); return { s, i, w, e: 1.96 * Math.sqrt(w * (1 - w) / N) }; }).sort((a, b) => b.w - a.w);
    const top = rows[0]; $("#oddstitle").textContent = `${lab[top.i]} wins ${Math.round(100 * top.w)}% of this pod`;
    const max = 60, pct = (x) => Math.min(100, Math.max(0, x * 100 / max * 100));
    const r = new Map(); g.forEach((x) => r.set(x[2], (r.get(x[2]) || 0) + 1));
    const lo = Math.min(...r.keys()), hi = Math.max(...r.keys()), most = Math.max(...r.values());
    const cols = Array.from({ length: hi - lo + 1 }, (_, k) => lo + k), won = g.filter((x) => x[1] >= 0), first = won.filter((x) => x[3] === 0).length / (won.length || 1);
    const quick = won.reduce((a, b) => b[2] < a[2] ? b : a, won[0]), long = won.reduce((a, b) => b[2] > a[2] ? b : a, won[0]), dog = rows.at(-1), upset = won.find((x) => x[1] === dog.i);
    const link = (x, t) => x ? `<button data-seed="${x[0]}">${t}</button>` : "";
    $("#oddsout").innerHTML = `<div class="bars">${rows.map((x) => `<div class="bar" style="${col(x.s)}">${face(x.s)}<b>${esc(lab[x.i])}</b><output>${(100 * x.w).toFixed(1)}% <small>±${(100 * x.e).toFixed(1)}</small></output>
      <div class="track"><div style="width:${pct(x.w)}%"></div><i style="left:${pct(x.w - x.e)}%;width:${pct(x.w + x.e) - pct(x.w - x.e)}%"></i></div></div>`).join("")}<p class="dim">Dashed line: an even 25%. ${N.toLocaleString("en")} of ${n.toLocaleString("en")} games.</p></div>
      <div class="block"><h2>When the game ends</h2><div><div class="hist">${cols.map((k) => `<div style="height:${100 * (r.get(k) || 0) / most}%" title="Round ${k}: ${r.get(k) || 0} games (${(100 * (r.get(k) || 0) / N).toFixed(1)}%)"></div>`).join("")}</div><div class="axis">${cols.map((k) => `<span>${cols.length < 14 || k % 2 === 0 ? k : ""}</span>`).join("")}</div></div>
      <p>Last round of the game. The player going first won ${Math.round(100 * first)}%.</p>
      <h2>Watch one of these</h2><div class="row">${link(quick, `Quickest: round ${quick?.[2]}`)}${link(long, `Longest: round ${long?.[2]}`)}${link(upset, `${esc(lab[dog.i])} wins`)}</div></div>`;
  };
  $("#run").disabled = $("#every").disabled = true;
  try { let t = 0; const g = await simulate(p, from, n, (x) => { if (performance.now() - t > 120) { t = performance.now(); draw(x); } }, () => me === run); if (me === run) draw(g); } catch (e) { toast(e.message); }
  if (me === run) $("#run").disabled = $("#every").disabled = false;
}
$("#run").onclick = runPod;
$("#oddsout").onclick = (e) => { const s = e.target.dataset.seed; if (s) { seed = +s; odds = null; deal({}); } };
$("#every").onclick = async () => {
  const me = ++run, all = Object.keys(D), n = +$("#games").value, combos = [];
  for (let a = 0; a < all.length; a++) for (let b = a + 1; b < all.length; b++) for (let c = b + 1; c < all.length; c++) for (let d = c + 1; d < all.length; d++) combos.push([all[a], all[b], all[c], all[d]]);
  const res = new Map(); $("#run").disabled = $("#every").disabled = true;
  const draw = () => {
    const mean = (s) => { const v = [...res].filter(([k]) => k.split(",").includes(s)).map(([, r]) => r[s]); return v.reduce((a, b) => a + b, 0) / (v.length || 1); };
    const list = [...all].sort((a, b) => mean(b) - mean(a));
    $("#oddstitle").textContent = `${short(list[0])} is the strongest across every pod`;
    $("#oddsout").innerHTML = `<div class="wide scroll"><table><thead><tr><th>Win % in the pod without…</th>${list.map((s) => `<th>${esc(short(s))}</th>`).join("")}<th>Average</th></tr></thead><tbody>${list.map((s) => `<tr><td><span class="p" style="${col(s)}">${esc(short(s))}</span></td>${list.map((o) => { const k = combos.find((c) => !c.includes(o))?.join(), r = o !== s && res.get(k); return `<td>${o === s ? "" : r ? (100 * r[s]).toFixed(1) : "…"}</td>`; }).join("")}<td class="avg">${(100 * mean(s)).toFixed(1)}</td></tr>`).join("")}</tbody></table></div><p class="wide dim">${n.toLocaleString("en")} games per pod; an even share is 25%. Both this and the table use the engine's quick pilot, which plays straightforward decks better than intricate ones.</p>`;
  };
  try { for (const c of combos) { const g = await simulate(c, 1, n, () => {}, () => me === run); if (me !== run) return; res.set(c.join(), Object.fromEntries(c.map((s, i) => [s, share(g, i)]))); draw(); } } catch (e) { toast(e.message); }
  $("#run").disabled = $("#every").disabled = false;
};

// ---- decks
function drawDeck(s) {
  const d = D[s], info = new Map(cards.map((c) => [c[0], c]));
  $("#deckpick").innerHTML = Object.keys(D).map((k) => `<button data-s="${k}" aria-pressed="${k === s}" style="${col(k)}">${face(k)}${esc(short(k))}</button>`).join("");
  const groups = [["creature", "Creatures"], ["artifact", "Artifacts"], ["enchantment", "Enchantments"], ["instant", "Instants"], ["sorcery", "Sorceries"], ["land", "Lands"]];
  const own = Object.entries(d.cards);
  $("#decklist").innerHTML = `<div class="deckhead" style="--art:url(${img(d.commander, "art_crop")})"><h1>${esc(d.name)}</h1><p>${esc(d.commander)}. ${own.filter(([n]) => !info.get(n)?.[4]).length} of ${own.length} different cards follow their rules exactly; a line under a card says where the engine differs.</p></div>` +
    groups.map(([k, t]) => { const l = own.filter(([n]) => info.get(n)?.[1] === k).sort((a, b) => info.get(a[0])[2] - info.get(b[0])[2] || a[0].localeCompare(b[0])); return l.length ? `<h2>${t} (${l.reduce((a, b) => a + b[1], 0)})</h2><div class="cards">${l.map(([n, c]) => { const x = info.get(n); return `<figure><img loading="lazy" src="${img(n)}" alt="${esc(n)}">${c > 1 || x[4] || x[5] ? `<figcaption>${c > 1 ? `<b>${c} copies.</b> ` : ""}${x[4] ? `Differs: ${esc(x[4])}. ` : ""}${x[5] ? `The pilot: ${esc(x[5])}.` : ""}</figcaption>` : ""}</figure>`; }).join("")}</div>` : ""; }).join("");
}
$("#deckpick").onclick = (e) => { const b = e.target.closest("button"); if (b) drawDeck(b.dataset.s); };

// ---- sections
function show(v) {
  for (const m of $$(".view")) m.hidden = m.id !== v;
  const tab = v === "lobby" ? "table" : v;
  $$("nav button").forEach((b) => b.dataset.tab === tab ? b.setAttribute("aria-current", "page") : b.removeAttribute("aria-current"));
  document.body.classList.toggle("playing", v === "table");
  if (v !== "table") { stop(); scrollTo(0, 0); }
}
$("nav").onclick = (e) => {
  const t = e.target.dataset.tab; if (!t) return;
  if (t === "table") { show(G ? "table" : "lobby"); if (G) render(); }
  if (t === "odds") { show("odds"); if (!$("#oddsout").innerHTML) runPod(); }
  if (t === "decks") { show("decks"); if (!$("#decklist").innerHTML) drawDeck(pod[0]); }
};

// ---- start
try {
  const [s, b] = await Promise.all([fetch("site.json").then((r) => r.json()), fetch("engine.wasm").then((r) => { if (!r.ok) throw new Error(`engine: ${r.status}`); return r.arrayBuffer(); })]);
  site = s;
  for (const [slug, text] of s.decks) {
    const d = JSON.parse(text), cost = JSON.parse(s.oracle)[d.commander].cost;
    D[slug] = { ...d, slug, short: d.commander.split(/, | of /)[0].replace(/^Ghoulcaller /, ""), color: COLOR[cost.match(/[WUBRG]/)?.[0]] || "white" };
  }
  const h = new URLSearchParams(location.hash.slice(1)), want = h.get("pod")?.split(",");
  if (want?.length === 4 && want.every((x) => D[x])) pod = want;
  if (!Array.isArray(pod) || pod.length !== 4 || !pod.every((x) => D[x])) pod = Object.keys(D).slice(0, 4);
  seed = parseInt(h.get("seed")) || 1 + Math.floor(Math.random() * 999999);
  const boot = { mod: await WebAssembly.compile(b), init: { oracle: s.oracle, maps: s.maps, decks: s.decks } };
  drawPods();
  $("#seats").innerHTML = "";
  pool = Array.from({ length: Math.max(1, Math.min(6, (navigator.hardwareConcurrency || 4) - 1)) }, () => new Engine(boot));
  cards = (await pool[0].ready).cards;
  show("lobby"); lobbyOdds();
  if (want) { const k = parseInt(h.get("seat")); deal({ seat: k >= 0 && k < 4 ? k : null }); }
} catch (e) {
  $("#oddsnote").textContent = `The engine didn't load: ${e.message}`;
}
