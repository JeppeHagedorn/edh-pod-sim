// A person's seat: every question of the engine (`Ask` in src/human.rs) at the table. What can be chosen is lit on the
// battlefield, in the hand or in a sheet of cards, and the panel below has the question, its buttons and the pilot's suggestion.
// The answer is one move: {act}, {pick} or {same}, {attack}, {block}, {pass}; {hold} answers nothing: it is the switch for one's own spells.
export function makeSeat({ $, $$, esc, img, art, face, cname, say, plain, rules, label, deckArt, send, undo, read, redraw, fights, held, cut, cutSays }) {
  const dock = $("#dock"), sheet = $("#sheet");
  let A = null, S = null, me = 0, U = {}, at = 0, past = [], tiles = new Map(), mats = new Map(), N = 0, touch = false, nav = false;
  const count = (n, w) => `${n} ${w}${n === 1 ? "" : "s"}`;
  const perm = (id) => S.bf.find((m) => m[0] === id);
  const size = (m) => m[10] ? ` ${m[4]}/${m[5]}` : "";
  const named = (id) => { const m = perm(id); return m ? cname(m[1]) + size(m) : "?"; };
  const whose = (p) => p === me ? "yours" : `${label(p)}'s`;
  const kbd = (k) => `<kbd>${k}</kbd>`;
  const one = () => A.max === 1 && !A.power;
  const power = () => U.on.reduce((n, i) => n + (perm(A.options[i].perm)?.[4] ?? 0) + (A.options[i].crews ?? 0), 0), enough = () => !A.power || power() >= A.power;

  // ---- plays of one card or permanent belong together
  const ZONE = [[/^command zone(, )?/, "Command zone"], [/^from exile(, )?/, "Exile"], [/^from the graveyard(, )?|^in the graveyard$/, "Graveyard"], [/^top of the library(, )?/, "Library"]];
  function groups() {
    const g = new Map(), hand = S.pl[me].hand;
    A.choices.forEach((c, i) => {
      if (c.kind === "pass") return;
      const z = ZONE.find((z) => z[0].test(c.how)), k = /^combo:|^the endless loop$/.test(c.how) ? `x${i}` : c.on ? `b${c.on}` : !z && hand.includes(c.card) ? `h${c.card}` : `z${c.card}`;
      g.has(k) || g.set(k, []);
      g.get(k).push({ ...c, i, zone: z?.[1] ?? "Elsewhere", more: z ? c.how.replace(z[0], "") : c.how });
    });
    return g;
  }
  const price = (c) => c.cost && !/^[^:]*\{/.test(c.more) ? `${c.cost} mana` : "";
  /** The play in words; `own`: its card is named above. */
  function verb(c, own) {
    const v = { land: "Play", cast: "Cast", cycle: "Cycle", equip: "Equip", ability: "Use" }[c.kind] ?? "Use", n = own ? "" : ` ${cname(c.card)}`, p = price(c);
    const t = c.kind === "ability" && c.more ? (own ? c.more : `${cname(c.card)}: ${c.more}`) : `${v}${n}${c.more ? (own || c.kind === "equip" ? ` ${c.more}` : ` (${c.more})`) : ""}`;
    return (t[0].toUpperCase() + t.slice(1)) + (p ? `, ${p}` : "");
  }
  const own1 = () => /: respond first\?$/.test(A.title);
  const passWord = () => ({ main1: "Go to combat", main2: "End turn", tricks: /before blocks/.test(A.title) ? "On to blocks" : "On to damage", end: "Do nothing", respond: own1() ? "Let it resolve" : "Let it happen" })[A.when] ?? "Pass";

  // ---- what is lit
  function open(ask, snap, seat, moves) {
    if (ask !== A) {
      U = { sel: null, only: null, on: [], to: new Map(), aim: null, away: false, same: false };
      at = performance.now(); N = moves;
      past = past.filter((x) => x[0] < N);
      const k = ask.ask === "pick" ? JSON.stringify([snap.turn, ask.title, ask.card, ask.options]) : "";
      U.again = !!k && past.some((x) => x[1] === k); past.push([N, k]);
    }
    const first = ask !== A;
    A = ask; S = snap; me = seat;
    if (first && A.ask === "attack") { U.aim = A.hint[0]?.[1] ?? A.opps[0]; U.to = forced(); }
     tiles = new Map(); mats = new Map();
    light[A.ask]?.();
  }
  function close() { A = null; tiles = new Map(); mats = new Map(); sheet.hidden = true; sheet.html = ""; delete dock.dataset.ask; document.body.classList.remove("asking", "start"); }
  // ---- an attack goes for a player, or for a planeswalker (256 + its id)
  const isBattle = (id) => /^protected by/.test(perm(id)[14]);
  const PW = 256, at0 = (t) => t < PW ? label(t) : cname(perm(t - PW)[1]), goals = () => [...A.opps, ...A.walkers.map((w) => PW + w[0])];
  const may = (i, t) => (A.only.find((o) => o[0] === i)?.[1] ?? goals()).includes(t);
  /** What attacks in any case, where the suggestion has it. */
  const forced = () => new Map(A.must.map((i) => [i, A.hint.find((h) => h[0] === i)?.[1] ?? goals().find((t) => may(i, t))]));
  const whom = (t) => t < PW ? t : A.walkers.find((w) => PW + w[0] === t)[1];
  /** Sends a creature there, or says why it can't. */
  function send1(i, t) {
    const n = named(i);
    if (!may(i, t)) { const l = goals().filter((t) => may(i, t)); if (l.length > 1) return `${n} can't attack ${at0(t)}.`; t = l[0]; }
    const tax = A.tax.find((x) => x[0] === whom(t));
    if (tax && [...U.to].filter(([k, q]) => k !== i && whom(q) === whom(t)).length >= tax[2]) return `No mana for ${tax[2] ? "another" : "an"} attack on ${label(whom(t))}: ${tax[1]} each.`;
    if (A.most === 1) U.to.clear();
    const lone = A.must.find((k) => k !== i && A.alone.includes(k));
    if (lone !== undefined) return `${named(lone)} has to attack, and attacks only alone.`;
    if (A.alone.includes(i)) { if (A.must.some((k) => k !== i)) return `${n} attacks only alone.`; U.to.clear(); }
    for (const k of A.alone) if (k !== i) U.to.delete(k);
    U.to.set(i, t);
    return "";
  }
  const limits = () => [A.most === 1 && A.can.length > 1 ? "Only one creature can attack." : "", A.must.length ? `${[...new Set(A.must.map(named))].join(", ")} ${A.must.length > 1 ? "have" : "has"} to attack.` : ""].filter(Boolean).join(" ");
  const light = {
    act() {
      const g = groups(), o = g.get(U.sel);
      if (!o) U.sel = null;
      for (const k of g.keys()) if (k[0] === "b") tiles.set(+k.slice(1), ["can"]);
      for (const c of o ?? []) if (c.to) tiles.set(c.to, ["target"]);
      if (U.sel?.[0] === "b") tiles.set(+U.sel.slice(1), ["chosen"]);
    },
    pick() {
      A.options.forEach((o, i) => {
        const k = U.on.indexOf(i), v = k < 0 ? ["target"] : ["chosen", one() ? "" : k + 1];
        if (o.perm != null) tiles.set(o.perm, v); else if (o.player != null) mats.set(o.player, v[0]);
      });
    },
    attack() {
      for (const i of A.can) { const q = U.to.get(i); tiles.set(i, q == null ? ["can"] : ["chosen", `→ ${at0(q)}`]); }
      for (const [w] of A.walkers) tiles.set(w, [U.aim === PW + w ? "chosen" : "target"]);
      for (const q of A.opps) mats.set(q, q === U.aim ? "chosen" : "target");
    },
    block() {
      for (const [x, l] of A.attackers) { for (const b of l) if (!tiles.has(b)) tiles.set(b, U.to.has(b) ? ["chosen", `→ ${cname(perm(U.to.get(b))[1])}`] : ["can"]); tiles.set(x, ["foe"]); }
      if (perm(U.sel)) { for (const [x, l] of A.attackers) if (l.includes(U.sel)) tiles.set(x, ["target"]); else if (x === U.sel) l.forEach((b) => { if (!U.to.has(b)) tiles.set(b, ["target"]); }); tiles.set(U.sel, ["chosen"]); }
    },
  };

  // ---- the suggestion: words, and what one click does
  function hint() {
    if (A.ask === "act") {
      const c = A.choices[A.hint];
      if (!c || c.kind === "pass") return { pass: true, go: () => answer({ act: 0 }) };
      const [k, g] = [...groups()].find(([, g]) => g.some((x) => x.i === A.hint));
      const x = g.find((x) => x.i === A.hint);
      return { text: k[0] === "x" ? x.how.replace(/^combo: /, "") : verb(x), ids: k[0] === "b" ? [+k.slice(1), c.to] : [c.to], go: () => answer({ act: A.hint }) };
    }
    if (A.ask === "pick") {
      const l = A.hint.map((i) => words(A.options[i]));
      return { text: l.length ? l.join(", ") : "none", ids: A.hint.map((i) => A.options[i].perm), go: () => answer({ pick: A.hint }) };
    }
    if (A.ask === "attack") {
      const n = goals().map((q) => [q, A.hint.filter((h) => h[1] === q).length]).filter((x) => x[1]);
      return { text: n.length ? n.map(([q, k]) => `${k} at ${at0(q)}`).join(", ") : "no attack", ids: A.hint.map((h) => h[0]), go: () => { U.to = new Map(A.hint); redraw(); } };
    }
    return { text: A.hint.length ? `block with ${A.hint.length}` : "no blocks", ids: A.hint.map((h) => h[0]), go: () => { U.to = new Map(A.hint); U.sel = null; redraw(); } };
  }
  function words(o) {
    const m = o.perm != null && perm(o.perm), t = plain(o.text ?? "");
    return [m ? named(o.perm) : o.card != null ? cname(o.card) : o.player != null ? (o.player === me ? "You" : label(o.player)) : "", t].filter(Boolean).join(", ");
  }

  // ---- answers
  function answer(m) {
    if (!A || performance.now() - at < 300) return; // the next question's button is in the same place: a double tap must not press both
    if (m.pick && U.same) m = { same: m.pick };
    dock.classList.add("busy"); send(m);
  }
  function choose(i, touch) {
    if (one()) { if (touch && A.options[i].text === undefined && U.on[0] !== i) { U.on = [i]; return redraw(); } return answer({ pick: [i] }); }
    const k = U.on.indexOf(i);
    if (k >= 0) U.on.splice(k, 1); else if (U.on.length < A.max) U.on.push(i); else return;
    redraw();
  }
  function select(k) {
    const o = groups().get(k); if (!o) return false;
    // a mouse plays a card with nothing to decide at once; a finger first sees what it touched
    if (o.length === 1 && !touch && k[0] !== "b" && !o[0].to && (o[0].kind === "land" || o[0].kind === "cast") && !o[0].more) { answer({ act: o[0].i }); return true; }
    U.sel = U.sel === k ? null : k; U.only = null; redraw(); return true;
  }
  /** Of a stack of equal creatures the first one that isn't chosen yet. */
  const next = (ids, f) => ids.find(f);
  const does = {
    main() {
      if (A.ask === "act") return U.sel ? null : answer({ act: 0 });
      if (A.ask === "attack") return answer({ attack: [...U.to] });
      if (A.ask === "block") return answer({ block: [...U.to] });
      if (U.on.length >= A.min && U.on.length <= A.max && enough() && (!one() || U.on.length || !A.min)) answer({ pick: U.on });
    },
    sug: () => hint().go(),
    turn: () => answer({ pass: "turn" }), mine: () => answer({ pass: "mine" }), ever: () => answer({ pass: "all" }),
    hold: () => answer({ hold: !held() }),
    undo: () => { if (N) { dock.classList.add("busy"); undo(); } },
    back: () => { if (U.only) U.only = null; else U.sel = null; redraw(); },
    clear: () => { U.on = []; U.note = ""; U.to = A.ask === "attack" ? forced() : new Map(); U.sel = U.only = null; redraw(); },
    all: () => { U.note = ""; for (const i of A.can) { if (A.alone.includes(i) && A.can.length > 1 || A.most === 1 && U.to.size) continue; if (may(i, U.aim)) U.note ||= send1(i, U.aim); } redraw(); },
    same: () => { U.same = !U.same; redraw(); },
    table: () => { U.away = !U.away; redraw(); },
  };
  /** A click on a permanent (all equal ones of its stack); false: nothing to do with the question. */
  function clickPerm(ids) {
    if (!A) return false;
    if (A.ask === "act") {
      const g = groups(), t = U.sel && g.get(U.sel)?.filter((c) => c.to && ids.includes(c.to));
      if (t?.length > 1 && t[0].to === t[1].to) { U.only = t[0].to; redraw(); return true; } // more than one way to do it
      if (t?.length) { answer({ act: t[0].i }); return true; }
      const i = next(ids, (i) => g.has(`b${i}`));
      return i !== undefined && select(`b${i}`);
    }
    if (A.ask === "pick") {
      const o = (i) => A.options.findIndex((o) => o.perm === i), i = next(ids, (i) => o(i) >= 0 && !U.on.includes(o(i))) ?? next(ids, (i) => o(i) >= 0);
      if (i === undefined) return false;
      if (one() && A.options.filter((o) => o.perm === i).length > 1) { U.only = U.only === i ? null : i; redraw(); return true; }
      choose(o(i), touch); return true;
    }
    if (A.ask === "attack") {
      const w = A.walkers.find((w) => ids.includes(w[0]));
      if (w) { U.aim = PW + w[0]; U.note = ""; redraw(); return true; }
      const i = next(ids, (i) => A.can.includes(i));
      if (i === undefined) return false;
      U.note = "";
      if (U.to.get(i) !== U.aim && !(U.to.has(i) && !may(i, U.aim))) U.note = send1(i, U.aim);
      else if (A.must.includes(i)) U.note = `${named(i)} has to attack.`;
      else U.to.delete(i);
      redraw(); return true;
    }
    if (A.ask === "block") {
      const l = (x) => A.attackers.find((a) => a[0] === x)?.[1], can = (b) => A.attackers.filter((a) => a[1].includes(b)).map((a) => a[0]), x = next(ids, l), b = next(ids, (b) => can(b).length);
      if (x !== undefined) {
        if (U.sel != null && l(x).includes(U.sel)) { U.to.set(U.sel, x); U.sel = null; } else U.sel = U.sel === x ? null : x;
      } else if (b !== undefined) {
        const f = l(U.sel) && ids.find((b) => l(U.sel).includes(b) && !U.to.has(b));
        if (f !== undefined && f) U.to.set(f, U.sel);
        else if (U.to.has(b)) U.to.delete(b); else if (U.sel === b) U.sel = null; else if (can(b).length === 1) { U.to.set(b, can(b)[0]); U.sel = null; } else U.sel = b;
      } else return false;
      redraw(); return true;
    }
    return false;
  }
  function clickPlayer(p) {
    if (A?.ask === "pick") { const i = A.options.findIndex((o) => o.player === p); if (i >= 0) { choose(i); return true; } }
    if (A?.ask === "attack" && A.opps.includes(p)) { U.aim = p; U.note = ""; redraw(); return true; }
    return false;
  }

  // ---- the panel
  const btn = (d, t, cls = "", key = "", x = "") => `<button data-do="${d}" class="${cls}"${x}>${t}${key ? kbd(key) : ""}</button>`;
  const thumb = (name, t, sub, data, cls = "") => `<button class="opt ${cls}" ${data} data-card="${esc(name)}"><i style="${art(name)}"></i><span>${t}${sub ? `<small>${sub}</small>` : ""}</span></button>`;
  function panel({ title, sub = "", list = "", main, more = "", about = null, sug = true }) {
    const h = sug && hint(), over = h && !h.pass && !h.quiet;
    const own = S.active === me;
    const pass = A.ask === "act" && !U.sel || A.ask === "attack" ? (A.ask === "act" && A.when === "main2" ? "" : btn("turn", own ? "End turn" : "Pass this turn", "low", "E")) + btn("mine", own ? "To my next turn" : "To my turn", "low", "", ' title="What aims at you still asks"')
      + (A.when === "respond" && !own1() ? btn("ever", "To my turn, no matter what", "low", "", ' title="Not asked about what aims at you either"') : "")
      + (A.ask === "act" && (own || held()) ? `<button data-do="hold" class="low hold" aria-pressed="${held()}" title="${held() ? "On: after each spell you cast you are asked before it resolves" : "Off: you are asked about your own spells only where a response matters"}">Hold priority</button>` : "") : "";
    return `<div class="panel">${about != null ? `<button class="about" data-read="${esc(cname(about))}" data-card="${esc(cname(about))}" aria-label="Read ${esc(cname(about))}"><img src="${img(cname(about), "small")}" alt="${esc(cname(about))}"></button>` : ""}
      <div class="q"><div class="t"><h3>${title}</h3>${sub ? `<p>${sub}</p>` : ""}</div><div class="side">${about == null ? pass : ""}${btn("undo", "Undo", "low", "U", N ? "" : " disabled")}</div>${list ? `<div class="list">${list}</div>` : ""}
      <div class="acts">${main}${over ? `<button data-do="sug" class="sug" title="${esc(h.text.replace(/\{(\w)\}/g, "$1"))} (what the pilot would do: H)"><span>Suggested: ${rules(h.text)}</span>${kbd("H")}</button>` : ""}${more}${about == null ? "" : pass}</div></div></div>`;
  }
  const views = {
    act() {
      const g = groups(), o = g.get(U.sel);
      if (o) {
        // a row of Xs: the number is enough
        const xs = o.length > 4 && o.every((x) => x.kind === o[0].kind && /^X = \d+(, pay \d+ life)?$/.test(x.more));
        const c = o[0], aim = o.some((x) => x.to) && !U.only;
        return panel({ title: esc(cname(c.card)), sub: aim ? "Click it on the table, or choose here." : "", about: c.card, sug: false,
          list: o.filter((x) => !U.only || x.to === U.only).map((x) => `<button data-act="${x.i}" class="${xs ? "x " : ""}${o.length === 1 ? "main" : ""}${x.i === A.hint ? " hinted" : ""}">${rules(xs ? x.more : verb(x, true))}</button>`).join(""), main: btn("back", "Back", "", "Esc") });
      }
      const loose = [...g].filter(([k]) => k[0] === "x").map(([, [c]]) => `<button data-act="${c.i}" data-card="${esc(cname(c.card))}">${rules(c.how[0].toUpperCase() + c.how.slice(1))}</button>`).join("");
      const floats = S.pl[me].pool.some((n) => n > 0) && /^main/.test(A.when), lit = floats ? `You have unspent mana${g.size ? "" : ", but nothing to spend it on"}. It is lost when you move on.` : g.size ? "Lit cards can be used." : "", own = S.active === me, name = esc(label(S.active));
      const [t, sub] = { main1: ["Your main phase", lit], main2: ["Your second main phase", lit], tricks: ["Combat", /before blocks/.test(A.title) ? "Before anyone blocks: any tricks?" : "Before damage: any tricks?"], end: [own ? "End of your turn" : `End of ${name}'s turn`, "Last chance before the next turn."], respond: ["Do you respond?", ""] }[A.when] ?? ["Your move", lit];
      return panel({ title: A.title ? say(A.title) : t, sub: A.title && A.when === "respond" ? own1() ? "What you do now happens before it." : "Respond, or let it happen?" : sub, list: loose, about: A.card,
        main: btn("main", passWord(), `main${hint().pass ? " hinted" : ""}`, "Space") });
    },
    pick() {
      const many = !one(), n = U.on.length, words1 = A.options.every((o) => o.perm == null && o.player == null && o.card == null), list = [];
      let k = 0, plainly = "";
      A.options.forEach((o, i) => {
        if (U.only && o.perm !== U.only) return;
        const c = `${U.on.includes(i) ? "on" : ""}`, d = `data-opt="${i}"`, no = many && U.on.includes(i) ? `${U.on.indexOf(i) + 1}. ` : "", t = o.text ? rules(plain(o.card == null && o.player == null ? o.text[0].toUpperCase() + o.text.slice(1) : o.text)) : "";
        if (o.perm != null) { const m = perm(o.perm); list.push(thumb(cname(o.card), no + esc(named(o.perm)), [m && esc(whose(m[2])), m?.[3] ? "tapped" : "", t].filter(Boolean).join(", "), d, c)); }
        else if (o.player != null) list.push(`<button class="opt ${c}" ${d}><i style="${deckArt(o.player)}"></i><span>${no}${o.player === me ? "You" : esc(label(o.player))}<small>${S.pl[o.player].life} life${t ? `, ${t}` : ""}</small></span></button>`);
        else if (o.card == null) {
          k++; const b = `<button ${d} class="${c}${words1 && !many && A.hint[0] === i ? " hinted" : ""}">${no}${t}${words1 && A.options.length < 10 ? kbd(k) : ""}</button>`;
          if (words1) list.push(b); else plainly += b; // "None" stays in view beside a long list
        }
      });
      const hand = S.turn > 0 && A.options.some((o) => o.hand), board = tiles.size || mats.size;
      const where = board ? "Click it on the table, or choose here." : loose().length ? "" : hand ? "Choose in your hand." : "";
      const pow = A.power ? ` Power ${power()} of ${A.power}.` : "";
      const need = many ? A.power ? pow.trim() : A.min === A.max ? `${n} of ${A.min} chosen.` : `${n} chosen, ${A.min ? `${A.min} to ${A.max}` : `up to ${A.max}`}.` : "";
      const main = many ? btn("main", n ? `Done (${n})` : A.min ? "Done" : "None", "main", "Space", n < A.min || !enough() ? " disabled" : "") : n ? btn("main", `Choose ${esc(words(A.options[U.on[0]]))}`, "main", "Space") : A.min === 0 ? btn("main", "None", "", "Space") : "";
      const more = plainly + (n || U.only ? btn("clear", "Clear", "low", "Esc") : "") + (S.turn > 0 && loose().length ? btn("table", U.away ? "Show the cards" : "See the table", "low") : "")
        + (U.again ? `<label class="same"><input type="checkbox" data-same ${U.same ? "checked" : ""}> Same answer all turn</label>` : "");
      return panel({ title: say(A.title), sub: [need, where].filter(Boolean).join(" "), list: list.join(""), main, more, about: A.card, sug: !words1 || many });
    },
    attack() {
      const n = U.to.size, tax = (q) => A.tax.find((x) => x[0] === whom(q)), hit = (q) => A.can.filter((i) => U.to.get(i) === q).reduce((a, i) => a + Math.max(0, perm(i)[4]), 0), free = A.can.length - n;
      const total = goals().filter(hit).map((q) => `${hit(q)} at ${esc(at0(q))}`).join(", ");
      return panel({ title: "Who attacks?", sub: U.note ? `<b>${esc(U.note)}</b>` : [esc(limits()), n ? `Damage if nothing blocks: ${total || 0}.` : `Choose a player${A.walkers.some((w) => !isBattle(w[0])) ? " or planeswalker" : ""}${A.walkers.some((w) => isBattle(w[0])) ? " or battle" : ""}, then click your creatures.`].filter(Boolean).join(" "),
        list: goals().map((q) => `<button class="opt ${q === U.aim ? "on" : ""}" data-aim="${q}" aria-pressed="${q === U.aim}"><i style="${q < PW ? deckArt(q) : art(at0(q))}"></i><span>${esc(at0(q))}<small>${q < PW ? `${S.pl[q].life} life` : isBattle(q - PW) ? `${esc(label(whom(q)))} protects it, defense ${perm(q - PW)[9]}` : `${esc(whose(whom(q)))}, loyalty ${perm(q - PW)[9]}`}${tax(q) ? `, ${tax(q)[1]} mana an attacker` : ""}${hit(q) ? `, ${hit(q)} coming` : ""}</small></span></button>`).join(""),
        main: btn("main", n ? `Attack with ${n}` : "No attack", `main${!n && !A.hint.length ? " hinted" : ""}`, "Space"),
        more: (n && free === 0 && [...U.to.values()].every((q) => q === U.aim) ? "" : btn("all", `All at ${esc(at0(U.aim))}`, "", "A")) + (n > A.must.length ? btn("clear", "Clear", "low", "Esc") : ""), sug: A.hint.length > A.must.length || A.hint.some(([i, q]) => U.to.get(i) !== q) });
    },
    block() {
      const un = A.attackers.filter(([x]) => ![...U.to.values()].includes(x)), dmg = un.reduce((n, [x]) => n + Math.max(perm(x)[4], 0), 0), life = S.pl[me].life;
      const short = A.attackers.filter(([x]) => { const k = [...U.to.values()].filter((y) => y === x).length; return k === 1 && /\bmenace\b|except by two or more/i.test(rules.text(cname(perm(x)[1])).replace(/"[^"]*"/g, "")); });
      const row = ([x, can]) => {
        const m = perm(x), free = new Map();
        for (const b of can) if (!U.to.has(b)) { const p = perm(b), k = [p[1], p[4], p[5], p[8]].join(); free.set(k, [...(free.get(k) ?? []), b]); }
        const chip = (b, on, n) => `<button data-b="${b}" data-x="${x}" class="${on ? "on" : ""}" aria-pressed="${on}" data-card="${esc(cname(perm(b)[1]))}">${esc(named(b))}${n > 1 ? ` ×${n}` : ""}</button>`;
        return `<div class="duel"><span class="opt" data-card="${esc(cname(m[1]))}"><i style="${art(cname(m[1]))}"></i><span>${esc(named(x))}<small>${esc(whose(m[2]))}</small></span></span>${can.length ? `<span class="by">${can.filter((b) => U.to.get(b) === x).map((b) => chip(b, true)).join("")}${[...free.values()].map((l) => chip(l[0], false, l.length)).join("")}</span>` : `<small>can't be blocked</small>`}</div>`;
      };
      return panel({ title: "You are attacked", sub: `${dmg} unblocked damage, you have ${life} life${dmg >= life ? ": <b>that kills you</b>" : ""}.${short.length ? ` ${esc(cname(perm(short[0][0])[1]))} needs two blockers.` : U.sel != null ? " Now click the other creature." : ""}`,
        list: [...A.attackers].sort((a, b) => !a[1].length - !b[1].length).map(row).join(""), main: btn("main", U.to.size ? `Block with ${U.to.size}` : "No blocks", `main${!U.to.size && !A.hint.length ? " hinted" : ""}`, "Space"), more: U.to.size ? btn("clear", "Clear", "low", "Esc") : "", sug: !!A.hint.length });
    },
  };
  const loose = () => A?.ask === "pick" ? A.options.map((o, i) => [o, i]).filter(([o]) => o.card != null && o.perm == null && (!o.hand || S.turn === 0)) : [];
  /** Which option a card in hand stands for: its own place when each copy is one. */
  function handOption(h, k) {
    const l = A.options.map((o, i) => [o, i]).filter(([o]) => o.hand && o.card === h[k]), n = h.slice(0, k).filter((c) => c === h[k]).length;
    return (l[n] ?? l.at(-1))?.[1];
  }
  const pic = (name, d, cls, tag = "") => `<button ${d} class="${cls}" data-card="${esc(name)}" aria-label="${esc(name)}${cutSays(name)}"><span>${esc(name)}</span><img src="${img(name, "small")}" alt="">${cut(name)}${tag ? `<em>${tag}</em>` : ""}</button>`;
  function hand(s, p) {
    const h = s.pl[p].hand, g = A?.ask === "act" ? groups() : new Map(), extra = [...g].filter(([k]) => k[0] === "z");
    let out = h.map((c, k) => {
      let cls = "", d = `data-read="${esc(cname(c))}"`, tag = "";
      if (g.has(`h${c}`)) { d = `data-hand="h${c}"`; cls = U.sel === `h${c}` ? "can on" : "can"; }
      if (A?.ask === "pick" && s.turn > 0) { const i = handOption(h, k); if (i !== undefined) { d = `data-opt="${i}"`; const n = U.on.indexOf(i); cls = n >= 0 ? "can on" : "can"; tag = n >= 0 && !one() ? n + 1 : ""; } }
      return pic(cname(c), d, cls, tag);
    }).join("");
    out += extra.map(([k, o]) => pic(cname(o[0].card), `data-hand="${k}"`, U.sel === k ? "can on" : "can", o[0].zone)).join("");
    for (const cmd of deckArt.waiting(p, s.pl[p])) if (s.turn > 0 && !extra.some(([, o]) => cname(o[0].card) === cmd)) out += pic(cmd, `data-read="${esc(cmd)}"`, "", "Command zone");
    const top = s.pl[p].top;
    if (top != null && s.turn > 0 && !extra.some(([k]) => k === `z${top}`)) out += pic(cname(top), `data-read="${esc(cname(top))}"`, "", "Top of library");
    const part = A?.ask === "act" || A?.ask === "pick" && A.options.some((o) => o.hand);
    return `<div class="hand${part ? " live" : A ? " idle" : ""}" role="group" aria-label="${p === me && A ? "Your hand" : "Hand"}">${out}</div>`;
  }
  function drawSheet() {
    const l = loose(), start = S.turn === 0, off = !(l.length || start) || U.away;
    sheet.hidden = off; if (off) return;
    const big = start || l.length < 9, figs = l.length ? l.map(([o, i]) => {
      const n = U.on.indexOf(i), name = cname(o.card);
      return `<button data-opt="${i}" class="${n >= 0 ? "on" : ""}" data-card="${esc(name)}" aria-label="${esc(name)}${cutSays(name)}"><span>${esc(name)}</span><img src="${img(name)}" alt="">${cut(name)}${n >= 0 && !one() ? `<em>${n + 1}</em>` : ""}${o.text ? `<small>${rules(plain(o.text))}</small>` : ""}</button>`;
    }) : S.pl[me].hand.map((c) => `<button data-read="${esc(cname(c))}" data-card="${esc(cname(c))}" aria-label="${esc(cname(c))}${cutSays(cname(c))}"><span>${esc(cname(c))}</span><img src="${img(cname(c))}" alt="">${cut(cname(c))}</button>`);
    const key = JSON.stringify([N, A.title, l.length]), h = `<div class="fan${big ? " big" : ""}">${figs.join("")}</div>`;
    if (sheet.key !== key) { sheet.innerHTML = `${l.length > 12 ? `<input type="search" placeholder="Find a card (${l.length})" aria-label="Find a card">` : ""}<div class="body"></div>`; sheet.key = key; sheet.html = ""; }
    if (sheet.html !== h) { const y = sheet.scrollTop; $(".body", sheet).innerHTML = h; sheet.html = h; sheet.scrollTop = y; filter(); }
  }
  function filter() { const t = $("input", sheet)?.value.trim().toLowerCase() ?? ""; $$(".fan button", sheet).forEach((b) => { b.hidden = !b.dataset.card.toLowerCase().includes(t); }); }
  sheet.addEventListener("input", filter);

  function draw() {
    document.body.classList.add("asking"); document.body.classList.toggle("start", S.turn === 0); dock.classList.remove("busy"); dock.dataset.n = N; dock.dataset.ask = A.when ?? A.ask;
    const h = hand(S, me) + views[A.ask]();
    if (dock.html !== h) {
      const f = nav && dock.contains(document.activeElement) && JSON.stringify({ ...document.activeElement.dataset }), x = $(".hand", dock)?.scrollLeft ?? 0, y = $(".list", dock)?.scrollTop ?? 0, was = dock.n === N;
      dock.innerHTML = h; dock.html = h; dock.n = N;
      const row = $(".hand", dock); row.scrollLeft = x;
      // a card that can be used is never out of sight
      const lit = was ? null : $(".can", row), r = lit && lit.getBoundingClientRect(), b = row.getBoundingClientRect();
      if (r && ![...row.querySelectorAll(".can")].some((c) => { const q = c.getBoundingClientRect(); return q.left >= b.left && q.right <= b.right + q.width / 2; })) row.scrollLeft += r.left - b.left - 8;
      if (!was || U.sel !== dock.sel) { const h = $(".list .hinted", dock), l = $(".list", dock); if (h) l.scrollTop = Math.max(0, h.offsetTop - l.offsetTop - l.clientHeight / 2); }
      dock.sel = U.sel;
      if (was && $(".list", dock)) $(".list", dock).scrollTop = y;
      if (f) ($$("button", dock).find((b) => !b.disabled && JSON.stringify({ ...b.dataset }) === f) ?? $("button.main", dock) ?? $(".acts button", dock))?.focus({ preventScroll: true });
    }
    drawSheet();
  }

  // on a phone the sheet of cards ends where the panel begins
  new ResizeObserver(() => document.documentElement.style.setProperty("--dock", `${dock.offsetHeight}px`)).observe(dock);

  // ---- input
  addEventListener("pointerdown", (e) => { touch = e.pointerType === "touch"; nav = false; }, true);
  function click(e) {
    const b = e.target.closest("button"), d = b?.dataset; if (!b || b.disabled) return;
    if (d.read) return touch || nav || b.classList.contains("about") || e.currentTarget === sheet ? read(d.read) : undefined;
    if (!A) return;
    if (d.do) does[d.do]?.();
    else if (d.act) answer({ act: +d.act });
    else if (d.opt) choose(+d.opt, touch && (e.currentTarget === sheet || !!b.closest(".hand")));
    else if (d.hand) select(d.hand);
    else if (d.aim) { U.aim = +d.aim; U.note = ""; redraw(); }
    else if (d.b) { const i = +d.b, x = +d.x; U.to.get(i) === x ? U.to.delete(i) : U.to.set(i, x); U.sel = null; redraw(); }
  }
  dock.addEventListener("click", click); sheet.addEventListener("click", click);
  dock.addEventListener("change", (e) => { if ("same" in e.target.dataset) { U.same = e.target.checked; } });
  // the suggestion shows on the table what it means
  const show = (e) => { const on = A && e.target.closest?.(".sug"), ids = on ? hint().ids.filter(Boolean) : []; $$("#mats .hint").forEach((x) => x.classList.remove("hint")); ids.forEach((i) => X.tile(i)?.classList.add("hint")); };
  const X = { tile: (id) => $$("#mats .perm").find((t) => t.dataset.ids.split(",").includes(String(id))) };
  dock.addEventListener("pointerover", show); dock.addEventListener("focusin", show); dock.addEventListener("pointerleave", show);

  /** A key pressed while a question is open; true: used up. */
  function key(e) {
    if (e.key === "Tab" || e.key.startsWith("Arrow")) nav = true;
    if (!A || e.repeat && /^( |Enter)$/.test(e.key)) return !!A && e.repeat && /^( |Enter)$/.test(e.key);
    if ((e.ctrlKey || e.metaKey) && e.key === "z") { does.undo(); return true; }
    if (e.ctrlKey || e.metaKey || e.altKey) return false;
    const k = e.key.toLowerCase(), press = (d) => { const b = $(`[data-do="${d}"]`, dock); if (b && !b.disabled) does[d](); return true; };
    if (k === " " || k === "enter") return nav && e.target.closest?.("button,a,[role=slider]") ? false : press("main");
    if (k === "escape") { if (U.only) does.back(); else if (U.sel != null || U.on.length || U.to.size) does.clear(); else if (!sheet.hidden && loose().length) does.table(); return true; }
    if (k === "h") { hint().go(); return true; }
    if (k === "u") return press("undo");
    if (k === "e") return press(A.when === "main2" ? "main" : "turn");
    if (k === "a") return press("all");
    if (/^[1-9]$/.test(k) && A.ask === "pick" && A.options.every((o) => o.card == null && o.perm == null && o.player == null) && A.options[k - 1]) { choose(k - 1); return true; }
    if (/^[1-9]$/.test(k) && U.sel) { const o = groups().get(U.sel)?.[k - 1]; if (o) answer({ act: o.i }); return true; }
    return false;
  }
  return {
    open, close, draw, hand, key, clickPerm, clickPlayer,
    get asking() { return !!A; },
    tile: (id) => tiles.get(id), mat: (p) => mats.get(p) ?? "",
    /** Arrows for what is being decided: [creature, player or null, creature or null]. */
    links: () => !A ? [] : A.ask === "act" || A.ask === "pick" ? fights().flatMap(([a, l]) => l.map((b) => [b, null, a])) : [...U.to ?? []].map(([a, b]) => A.ask === "attack" ? b < PW ? [a, b, null] : [a, null, b - PW] : [a, null, b]),
  };
}
