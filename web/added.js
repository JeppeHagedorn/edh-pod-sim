// Decks that somebody adds to the page: a pasted list, looked up in the library (web/deck.js), kept in this browser, shared as a link that holds the deck itself.
export function makeAdded({ $, esc, store, D, site, oracle, deck, COLOR, BR, tile, pack, unpack, toast, bare, anyway, pips, changed, open, shortOf }) {
  const { FILL, FILLS, FILL_WORDS, Library, build, demands, drift, file, fillers, listed, misleads, missing, slug: slugOf, key, whole, wish } = deck;
  let lib = null, loading = null, editing = null, now = null, chosen = null, timer = 0, bracket = 0, fill = FILL;
  /** The library, loaded when it is first needed. */
  const load = () => loading ??= (async () => {
    const get = (n) => fetch(`library/${n}.json?v=${site.library}`).then((r) => { if (!r.ok) throw new Error(`library: ${r.status}`); return r.json(); });
    const [works, parts, blanks, names, combos] = await Promise.all(["works", "parts", "blanks", "names", "combos"].map(get));
    for (const [n, v] of Object.entries(names.tokens)) site.images[n] ??= v;
    lib = new Library({ works, parts, blanks, names, combos, oracle: JSON.parse(site.oracle), hand: Object.assign({}, ...site.maps.map(([, t]) => JSON.parse(t).cards)), brackets: site.brackets.rules });
    if (revive()) await changed(null);   // (they didn't load with the page)
    return lib;
  })().catch((e) => { loading = null; throw e; });

  // ---- the decks
  const files = new Map(), all = () => Object.values(D).filter((d) => d.added);
  // The browser's store is the truth, not this page: another tab may have added decks, and one that can't be read today may be readable tomorrow. So every change is made
  // to what is stored at that moment, one deck at a time, and nothing else in there is touched. `as`: the name (slug) that a deck of this page has in the store.
  const stored = () => { const l = store.get("decks", []); return Array.isArray(l) ? l : []; }, as = new Map();
  const nameOf = (r) => { try { return slugOf(r); } catch { return null; } }, isIn = (r, s) => { const n = nameOf(r); return n !== null && (n === s || n === as.get(s)); };
  const keep = (l) => { if (!store.set("decks", l)) toast("This browser doesn’t let the page keep the deck: copy its link"); };
  /** Writes a deck into the store, in the place of `old` or of itself; `only`: just if it is still there. */
  function put(s, old = null, only = false) {
    const { name, commander, partner, bracket, images } = D[s], one = { name, commander, partner, cards: whole(D[s]), bracket, images, ...D[s].fill === FILL ? {} : { fill: D[s].fill } }, l = stored(), mine = (x) => isIn(x, s) || old !== null && isIn(x, old), at = l.findIndex(mine);
    if (at < 0 && only) return;
    keep([...l.slice(0, at < 0 ? l.length : at), one, ...at < 0 ? [] : l.slice(at + 1).filter((x) => !mine(x))]); as.delete(s);
  }
  /** Takes in what is stored and not here yet, or is called otherwise there; true if there was something. */
  function revive() {
    let some = false, bad = 0;
    for (const r of stored()) {
      const n = nameOf(r), d = n && all().find((d) => !d.guest && isIn(r, d.slug)); if (d && d.name === r.name && d.bracket === r.bracket) continue;
      let s = null; try { s = enter(r); } catch { /* not a deck */ }
      if (s) { some = true; if (s !== n) as.set(s, n); } else bad++;
    }
    if (bad) toast(`${bad === 1 ? "One of your decks" : `${bad} of your decks`} can’t be read at the moment; nothing is deleted`);
    return some;
  }
  // another tab has added, changed or deleted a deck. One that is gone there stays here as a guest: a game may be going on with it
  addEventListener("storage", (e) => {
    if (e.key !== "podsim.decks" && e.key !== null) return;
    const l = stored(); let less = false;
    for (const d of all()) if (!d.guest && !l.some((r) => isIn(r, d.slug))) d.guest = less = true;
    if (lib && revive()) changed(null); else if (!lib && l.length) load().catch(() => {}); else if (less) changed(null, null, true);
  });
  /** Decks with the same commander go by the names that they were given. */
  function call() {
    const taken = new Set(), many = new Map();
    for (const d of Object.values(D)) { const k = d.added ? shortOf(d) : d.short; many.set(k, (many.get(k) ?? 0) + 1); if (!d.added) taken.add(k); }
    for (const d of all()) {
      const base = shortOf(d), k = many.get(base) < 2 || !d.name ? base : d.name.length > 28 ? `${d.name.slice(0, 27).trim()}…` : d.name; let x = k, i = 2;
      while (taken.has(x)) x = `${k} (${i++})`;
      taken.add(x); d.short = x;
    }
  }
  /** A deck as it was kept or came with a link -> a deck of the page. Null if nothing can be done with it. */
  function enter(r, guest = false) {
    const d = build(lib, listed(r), { commander: [r.commander, r.partner], name: String(r.name || "").slice(0, 60), fill: r.fill });
    if (d.stop) return null;
    const f = file(lib, d), s = slugOf(d), rule = demands(lib, d), b = [1, 2, 3, 4, 5].includes(+r.bracket) ? +r.bracket : Math.max(2, rule.floor);
    const { with: own, ...plain } = f;
    for (const [n, o] of Object.entries(own.oracle)) oracle[n] ??= o;
    for (const [n, v] of Object.entries(r.images ?? {})) if (/^[0-9a-f-]{36}$/.test(v?.[0])) site.images[n] ??= [v[0], String(v[1] ?? "")];
    files.set(s, JSON.stringify(f));
    // (`cards`: the real ones, for links and the store; `deal`: what is shuffled, with the stand-ins)
    D[s] = { ...plain, cards: d.cards, lost: d.lost, deal: plain.cards, fill: d.fill, slug: s, added: true, guest: guest && !(D[s] && !D[s].guest), short: shortOf(plain), colors: [...(d.colors || "W")].map((c) => COLOR[c]), bracket: b, floor: rule.floor, images: r.images,
      bracket_why: `${rule.floor > 1 ? `The rules alone demand bracket ${rule.floor}: ${rule.why.join("; ")}.` : "The rules alone allow any bracket."}${rule.ask.length ? ` To think about: ${rule.ask.join("; ")}.` : ""}`,
      size: d.size, works: d.exact.n, near: d.near, part: d.part, blanks: d.blank, hollow: d.hollow, halved: d.halved, problems: d.problems };
    call(); return s;
  }
  const packed = (s) => { const d = D[s]; return pack({ n: d.name, c: [d.commander, d.partner].filter(Boolean), b: d.bracket, l: Object.entries(whole(d)).map(([n, k]) => `${k} ${n}`).join("\n"), ...d.fill === FILL ? {} : { f: d.fill[0] } }); };
  async function unpacked(x) {
    const o = await unpack(x), cards = {};
    for (const l of String(o.l).split("\n")) { const m = l.match(/^(\d{1,3}) (.+)$/); if (m) cards[m[2]] = +m[1]; }
    return { name: String(o.n ?? ""), commander: String(o.c?.[0] ?? ""), partner: o.c?.[1] ? String(o.c[1]) : null, bracket: +o.b, cards, fill: FILLS.find((x) => x[0] === o.f) ?? FILL };
  }
  /** Pictures of the cards that the page doesn't know yet: Scryfall is asked for them by name. */
  async function pictures(s) {
    const d = D[s]; if (!d) return;
    const front = (n) => n.split(" // ")[0], want = [d.commander, d.partner, ...Object.keys(d.cards)].filter((n) => n && !site.images[n]), got = d.images ?? {};
    try {
      for (let k = 0; k < want.length; k += 75) {
        const r = await fetch("https://api.scryfall.com/cards/collection", { method: "POST", headers: { "Content-Type": "application/json", Accept: "application/json" }, body: JSON.stringify({ identifiers: want.slice(k, k + 75).map((name) => ({ name })) }) });
        if (!r.ok) break;
        for (const c of (await r.json()).data) { const n = want.find((n) => key(n) === key(front(c.name))) ?? want.find((n) => key(n) === key(c.name)); if (n) site.images[n] = got[n] = [c.id, c.artist ?? ""]; }
      }
    } catch { /* without pictures the cards are names */ }
    if (D[s]) { D[s].images = got; if (!D[s].guest) put(s, null, true); }
  }

  // ---- the form
  const box = () => $("#list"), form = $("#add");
  function start(text = "", old = null, r = null) {
    editing = old; chosen = r ? [r.commander, r.partner] : null; bracket = r?.bracket || 0; fill = r?.fill ?? FILL;
    box().value = text; $("#deckname").value = r?.name ?? "";
    $("#addtitle").textContent = old ? `Change ${D[old].name}` : "Add a deck";
    open("add"); look();
    if (!text) box().focus({ preventScroll: true });
  }
  /** Which commanders are blanks, in words. */
  const hollow = (d) => d.halved.length ? d.halved.length < d.hollow.length ? "One commander is a blank and the other lacks a line" : d.halved.length > 1 ? "Both commanders lack a line" : `The commander ${d.partner ? `${d.halved[0]} ` : ""}lacks a line` : d.hollow.length > 1 ? "Both commanders are blanks" : d.partner ? `One of the commanders, ${d.hollow[0]}, is a blank` : "The commander is one of the blanks";
  /** The switch: what takes the place of the missing cards. Nothing if none is missing that something can stand in for. `id` keeps the one of the form and the one of a deck's page apart. */
  const choice = (d, id) => { const { rest: k, lead } = missing(d); return !k ? "" : `<fieldset class="fill"><legend>In place of the ${lead ? "other " : ""}${k > 1 ? `${k} missing cards` : "missing card"}</legend>${FILLS.map((f) => `<label><input type="radio" name="fill-${id}" value="${f}"${d.fill === f ? " checked" : ""}><span><b>${FILL_WORDS[f][0]}</b>${pips(FILL_WORDS[f][1])}</span></label>`).join("")}</fieldset>`; };
  /** Which card becomes what, and why it is missing. */
  const swaps = (d) => {
    const l = fillers(lib, d), as = new Map(l.map((s) => [s.of, s.as])), row = (n, k, what, why, card = true) => `<li>${k > 1 ? `${k} ` : ""}<b${card ? ` data-card="${esc(n)}"` : ""}>${esc(n)}</b> → <b>${what}</b>${why ? `: <span>${esc(why)}</span>` : ""}</li>`;
    return [...d.blank.cards.map((c) => as.has(c.name) ? row(c.name, d.cards[c.name] ?? 1, as.get(c.name), c.why) : row(c.name, 1, "stays blank", `nothing stands in for a commander, and ${c.why}`)), ...Object.entries(d.lost).map(([n, k]) => row(n, k, "Cycler", "a name we don’t know", false))].join("");
  };
  const names = (l) => l.map((c) => `<li><b data-card="${esc(c.name)}">${esc(c.name)}</b>${c.why ? `: <span>${esc(c.why)}</span>` : ""}</li>`).join("");
  async function look() {
    const el = $("#report"), text = box().value, was = !!document.activeElement?.closest("#report .fill"); now = null; $("#save").disabled = true;
    if (!lib) { el.innerHTML = `<p class="dim">Getting the cards…</p>`; try { await load(); } catch { el.innerHTML = `<p class="wrong">The cards didn’t load. <button id="again2">Try again</button></p>`; $("#again2").onclick = look; return; } if (box().value !== text) return look(); }
    if (!text.trim()) { el.innerHTML = `<p class="dim">${(Object.keys(lib.works).length).toLocaleString("en")} cards work here and ${Object.keys(lib.parts).length.toLocaleString("en")} more but for a line, most of them converted from <a href="https://github.com/Card-Forge/forge">Forge</a>’s (<a href="LICENSE">GPL-3.0</a>). For whatever doesn’t work yet a basic land or a cycler stands in; you can choose.</p>
      <section><h2>Or start from one of these</h2><div class="row">${site.lists.map((l, i) => `<button data-list="${i}">${esc(l.name)}</button>`).join("")}</div><p class="dim">Six Commander precons as they were sold. You see how much of a deck works before you save it.</p></section>`; $("#leads").innerHTML = ""; return; }
    const d = build(lib, text, { commander: chosen, name: $("#deckname").value.trim(), fill }); now = d;
    $("#deckname").placeholder = d.name || "Name of the deck";
    // the commander, and a second one where that is allowed
    const lead = d.commander && lib.card(d.commander), two = lead?.about.p ? d.leads.filter((n) => n !== d.commander && lib.card(n).about.p) : [], opt = (l, v) => l.map((n) => `<option${n === v ? " selected" : ""}>${esc(n)}</option>`).join("");
    const html = !d.leads.length ? "" : `<label>Commander <select id="lead">${d.commander ? "" : `<option value="">choose one</option>`}${opt(d.leads, d.commander)}</select></label>${two.length || d.partner ? `<label>and <select id="lead2"><option value="">nobody</option>${opt([...new Set([d.partner, ...two].filter(Boolean))], d.partner)}</select></label>` : ""}${d.guess ? `<span class="dim">Our guess: the list doesn’t say.</span>` : ""}`;
    if ($("#leads").innerHTML !== html) $("#leads").innerHTML = html;
    if (!d.commander) { el.innerHTML = wrong(d); return; }
    const r = demands(lib, d), gone = missing(d), n = gone.of, stay = d.fill === "blanks", third = !gone.n ? "0 missing" : stay ? `${gone.n} as blanks` : `${gone.n} don’t work yet`, pct = (x) => `${100 * x / n}%`, no = misleads(d), s = slugOf(d), tier = bracket || d.bracket || 2;
    el.innerHTML = `${wrong(d)}
      <section><h2>${n - gone.n - gone.part} of ${n} cards work${gone.part ? `, ${gone.part} more but for a line` : ""}</h2>
      <div class="cover" role="img" aria-label="${d.exact.n} work exactly, ${d.near.n} nearly, ${gone.part} but for a line, ${third}"><i style="width:${pct(d.exact.n)}"></i><i style="width:${pct(d.near.n)}"></i><i style="width:${pct(gone.part)}"></i><i style="width:${pct(gone.n)}"></i></div>
      <p class="key"><span><i></i>${d.exact.n} exactly</span><span><i></i>${d.near.n} nearly</span><span><i></i>${gone.part} but for a line</span><span><i></i>${third}</span></p>
      ${choice(d, "add")}
      ${no && !bare.has(s) ? `<p class="why"><b>No win rate</b> for this deck, because it would mislead: ${esc(no)}. You can still watch it and play it. ${anyway(s)}</p>` : ""}
      ${gone.much && !(no && !bare.has(s)) ? `<p>${no ? "The lobby and Odds will show its win rate all the same. " : ""}${d.hollow.length ? `<b>${esc(hollow(d))}</b>, so this deck ${d.halved.length === d.hollow.length ? "may play without its plan" : "plays without its plan"}. ` : ""}${drift(d, !gone.n ? gone.part > 1 ? "The missing lines" : "The missing line" : gone.part ? "What is missing" : gone.n === 1 ? "The missing card" : stay ? "The blanks" : "The missing cards")}</p>` : ""}
      ${gone.n ? `<details${gone.n < 16 ? " open" : ""}><summary>${stay || !gone.rest ? "The blanks, and why" : "Which card becomes what, and why"}</summary><ul>${stay ? names([...d.blank.cards, ...Object.keys(d.lost).map((n) => ({ name: n, why: "a name we don’t know: left out" }))]) : swaps(d)}</ul></details>` : ""}
      ${gone.part ? `<details${gone.part < 16 ? " open" : ""}><summary>Which line is missing</summary><ul class="lines">${d.part.cards.map((c) => `<li><b data-card="${esc(c.name)}">${esc(c.name)}</b> works without: ${c.missing.map((l) => `<q>${pips(esc(l))}</q>`).join(" and ")}</li>`).join("")}</ul></details>` : ""}
      ${wish(d) ? `<p class="wish"><a class="button" href="${esc(wish(d))}" target="_blank" rel="noopener noreferrer">Ask for these cards</a> <span class="dim">Opens GitHub in a new tab with the names of these cards filled in, and nothing else about your deck or you. You send it there yourself, from your own account.</span></p>` : ""}
      ${d.near.n ? `<details><summary>Where the others differ</summary><ul>${names(d.near.cards)}</ul></details>` : ""}</section>
      <section><h2>Bracket</h2><p>${r.floor > 1 ? `The rules demand ${r.floor} or more: ${esc(r.why.join("; "))}.` : "The rules allow any."}${r.ask.length ? ` ${esc(`${r.ask[0][0].toUpperCase()}${r.ask.join("; ").slice(1)}`)}.` : ""}</p>
      <label>It plays in <select id="tierof">${Object.values(BR).map((b) => `<option value="${b.n}"${b.n < r.floor ? " disabled" : ""}${b.n === Math.max(tier, r.floor) ? " selected" : ""}>${b.n}, ${esc(b.name)}</option>`).join("")}</select></label>${d.bracket && !bracket ? `<p class="dim">The list itself says ${d.bracket}.</p>` : ""}</section>`;
    if (was) $("#report .fill :checked")?.focus({ preventScroll: true });
    $("#save").disabled = d.stop;
  }
  function wrong(d) {
    const l = d.problems.map((p) => `<li>${esc(p.text)}</li>`).join("");
    const maybe = d.unknown.filter((u) => u.like.length).map((u) => `<p class="fix">“${esc(u.name.slice(0, 60))}”: ${u.like.map((n) => `<button data-was="${esc(u.name)}" data-is="${esc(n)}">${esc(n)}</button>`).join("")}</p>`).join("");
    return `<section>${d.commander ? `<p class="${d.problems.length ? "" : "good"}">${esc([d.commander, d.partner].filter(Boolean).join(" and "))}, ${d.size} cards.${d.problems.length ? "" : " The list is in order."}${d.left ? ` ${d.left} of the sideboard left out.` : ""}</p>` : ""}
      ${l ? `<ul class="wrong">${l}</ul>` : ""}${maybe}${d.odd.length ? `<details><summary>${d.odd.length} line${d.odd.length > 1 ? "s" : ""} without a card</summary><ul>${d.odd.slice(0, 40).map((x) => `<li>${esc(x.slice(0, 90))}</li>`).join("")}</ul></details>` : ""}</section>`;
  }
  box().addEventListener("input", () => { chosen = null; clearTimeout(timer); timer = setTimeout(look, 250); });
  $("#deckname").addEventListener("input", () => { if (now) now.name = $("#deckname").value.trim() || $("#deckname").placeholder; });
  form.addEventListener("change", (e) => {
    if (e.target.id === "lead") { chosen = [e.target.value]; look(); }
    if (e.target.id === "lead2") { chosen = [now.commander, e.target.value || null]; look(); }
    if (e.target.name === "fill-add") { if (now && bare.has(slugOf(now))) bare.add(slugOf({ ...now, fill: e.target.value })); fill = e.target.value; look(); }   // (a number that was asked for is there with another choice, too)
    if (e.target.id === "tierof") bracket = +e.target.value;
    if (e.target.id === "listfile" && e.target.files[0]) e.target.files[0].text().then((t) => { chosen = null; box().value = t; e.target.value = ""; look(); });
  });
  form.addEventListener("click", (e) => {
    const l = e.target.closest("[data-list]"); if (l) { chosen = null; bracket = 0; box().value = site.lists[l.dataset.list].text; look(); return; }
    const b = e.target.closest("[data-was]"); if (!b) return;
    box().value = box().value.split("\n").map((l) => l.replace(b.dataset.was, () => b.dataset.is)).join("\n"); look();
  });
  $("#save").onclick = async () => {
    clearTimeout(timer); await look(); if (!now || now.stop) return;
    const old = editing, r = { ...now, name: $("#deckname").value.trim() || now.name, bracket: +$("#tierof").value, images: old ? D[old].images : undefined }, had = D[slugOf(now)];
    const s = enter({ ...r, images: r.images ?? had?.images }); if (!s) return toast("This deck can’t play yet");
    D[s].guest = false; put(s, old);
    if (old && old !== s) { delete D[old]; files.delete(old); as.delete(old); }
    call(); editing = null; $("#save").disabled = true;
    const done = pictures(s);
    await Promise.race([done, new Promise((ok) => setTimeout(ok, 2500))]);
    await changed(s, old); toast(old ? "Changed" : had && !had.guest ? "This deck was here already" : "Added");
    done.then(() => changed(s, null, true));
  };
  /** Something else takes the place of the missing cards of a deck that is here: another deck for the engine, in the place of this one. */
  async function refill(s, to) {
    const { guest } = D[s], n = enter({ ...D[s], cards: whole(D[s]), lost: null, fill: to }, guest); if (!n || n === s) return;
    if (bare.has(s)) bare.add(n);
    if (!guest) put(n, s);
    delete D[s]; files.delete(s); as.delete(s); call(); await changed(n, s);
  }
  $("#cancel").onclick = () => open(editing ? "decks" : "lobby", editing);

  return {
    load, all, pictures, packed, files: () => [...files],
    add: () => start(),
    edit: (s) => load().then(() => start(listed(D[s]), s, D[s])),
    hollow, look, choice, refill, keep: (s) => { D[s].guest = false; put(s); pictures(s); },
    remove: (s) => { keep(stored().filter((r) => !isIn(r, s))); delete D[s]; files.delete(s); as.delete(s); call(); },
    /** A link that holds a deck: the form with it, or the deck itself if it is here already. */
    async offer(x) { await load(); const r = await unpacked(x), d = build(lib, listed(r), { commander: [r.commander, r.partner], fill: r.fill }), s = slugOf(d); if (D[s]) return s; start(listed(r), null, r); return null; },
    /** What was kept in this browser, and the decks that a game's link brings along. */
    async restore(links) {
      if (!stored().length && !links.length) return;
      await load();
      for (const x of links) try { const s = enter(await unpacked(x), true); if (s && D[s].guest) await Promise.race([pictures(s), new Promise((ok) => setTimeout(ok, 2500))]); } catch { toast("A deck in this link can’t be read"); }
    },
  };
}
