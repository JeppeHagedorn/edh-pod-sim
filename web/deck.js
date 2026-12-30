// A deck out of a pasted list: names looked up in the library (data/library, tools/library.py), checked by the rules of Commander, and turned into
// a deck file for the engine that brings its cards along. No page in here: tools/deck.mjs and the tests use it too.
/** What a name is looked up by: letters and digits only (the same as in tools/library.py). */
export const key = (s) => s.toLowerCase().replace(/æ/g, "ae").replace(/œ/g, "oe").normalize("NFD").replace(/[^a-z0-9]/g, "");
const WUBRG = "WUBRG";
export const COLORS = { W: "white", U: "blue", B: "black", R: "red", G: "green" };

/** The library: `works`, `parts`, `blanks`, `names` as in data/library; `oracle`: facts of the cards made by hand, `hand`: their entries, `brackets`: data/brackets.json. */
export class Library {
  constructor({ works, parts, blanks, names, combos, oracle, hand, brackets }) {
    Object.assign(this, { works: works.cards, parts: parts.cards, able: new Set(parts.lead), tokens: { ...works.tokens, ...parts.tokens }, blanks: blanks.cards, why: blanks.why, names, oracle, hand, brackets, forge: works.forge, pairs: combos.pairs });
    for (const o of [this.works, this.parts, this.blanks, this.tokens, this.oracle, this.hand]) Object.setPrototypeOf(o, null);   // ("constructor" is no card)
    this.index = new Map(); this.liked = new Map();
    for (const l of [names.worlds, names.faces]) for (const [a, n] of Object.entries(l)) if (this.at(n)) this.index.set(key(a), n);
    for (const l of [this.blanks, this.parts, this.works]) for (const n in l) this.index.set(key(n), n);
    this.banned = new Set(names.banned);
  }
  /** What the library has of a card. */
  at(n) { return this.works[n] ?? this.parts[n] ?? this.blanks[n]; }
  /** The name of a card here, whatever it was called in a list; or undefined. */
  find(s) {
    const get = (x) => { const k = key(x); return k ? this.index.get(k) : undefined; };
    return (this.at(s) ? s : undefined) ?? get(s) ?? get(s.replace(/^A-/, "")) ?? (s.includes("/") ? s.split(/\s*\/+\s*/).map(get).find(Boolean) : undefined);
  }
  /** {name, cost, type, pt, text, colors: identity, about, entry, note, state: "exact" | "near" | "part" | "blank", why, missing} `part`: it works but for the printed lines in `missing`; `able`: as a commander, too. */
  card(n) {
    const c = this.at(n), o = c[6] === 0 ? this.oracle[n] : null, e = c[6] === 0 ? this.hand[n] : c[6];
    const blank = !!e?.blank, missing = e?.missing ?? [];
    return { name: n, cost: o ? o.cost ?? "" : c[0], type: o ? o.type : c[1], pt: o ? (o.power != null ? `${o.power}/${o.toughness}` : "") : c[2], text: (o ? o.text : c[3]) || "", colors: c[4], about: c[5] || {}, entry: e, ours: !!o,
      missing, able: !blank && (!missing.length || this.able.has(n)), state: blank ? "blank" : missing.length ? "part" : e?.note ? "near" : "exact", why: blank ? c[7] != null ? this.why[c[7]] : e?.note : e?.note ?? "" };
  }
  /** Names that look like this one, the nearest first. */
  like(s) {
    const k = key(s); if (k.length < 3 || k.length > 60) return [];
    if (this.liked.has(k)) return this.liked.get(k);
    this.short ??= [...this.index].map(([x, n]) => [x, n, letters(x)]);
    const near = [], most = k.length < 5 ? 1 : Math.max(2, Math.min(4, Math.floor(k.length / 4))), mine = letters(k);
    for (const [x, n, l] of this.short) {
      if (x.length > 6 && k.length > 4 && x.startsWith(k)) { near.push([1 + (x.length - k.length) / 100, n]); continue; }
      if (Math.abs(x.length - k.length) > most || bits(l & ~mine) > most || bits(mine & ~l) > most) continue;
      const d = distance(k, x, most); if (d <= most) near.push([[...x].sort().join() === [...k].sort().join() ? .5 : d, n]);   // (the same letters in another order: a slip of the fingers)
    }
    const l = [...new Set(near.sort((a, b) => a[0] - b[0]).map((x) => x[1]))].slice(0, 3);
    this.liked.set(k, l); return l;
  }
}
/** Which letters a key has, a bit each: most names are ruled out by them. */
const letters = (k) => { let b = 0; for (let i = 0; i < k.length; i++) { const c = k.charCodeAt(i); b |= 1 << (c > 96 ? c - 97 : 26 + c % 5); } return b; };
const bits = (b) => { let n = 0; for (; b; b &= b - 1) n++; return n; };
/** Edits from one word to the other; more than `most`: most + 1. */
function distance(a, b, most) {
  let row = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    let prev = row[0], low = row[0] = i;
    for (let j = 1; j <= b.length; j++) { const t = row[j]; low = Math.min(low, row[j] = Math.min(t + 1, row[j - 1] + 1, prev + (a[i - 1] !== b[j - 1]))); prev = t; }
    if (low > most) return most + 1;
  }
  return row[b.length];
}

const OUT = /^(sideboard|side ?board|sb|maybe ?board|considering|tokens?|tokens? & extras|wish ?list|acquire ?board|stickers?|attractions?|planes|schemes)$/i, LEAD = /^(commanders?|command zone|general)$/i;
/** The cells of a table's line: "a","b ""c""",d */
function cells(s, by) {
  const out = []; let c = "", quoted = false;
  for (let i = 0; i < s.length; i++) { const x = s[i]; if (quoted) { if (x !== '"') c += x; else if (s[i + 1] === '"') { c += x; i++; } else quoted = false; } else if (x === '"') quoted = true; else if (x === by) { out.push(c.trim()); c = ""; } else c += x; }
  return [...out, c.trim()];
}
/** A table (.csv) with a line of headings, among them one for the name; or null. */
function table(text) {
  const all = text.split(/\r\n|\r|\n/).filter((l) => l.trim()); if (all.length < 2) return null;
  const by = [",", ";", "\t"].map((b) => [b, cells(all[0], b)]).sort((a, b) => b[1].length - a[1].length)[0], heads = by[1].map((h) => h.toLowerCase()), at = (re) => heads.findIndex((h) => re.test(h));
  const name = at(/^(card ?)?name$|^card$/), n = at(/^(count|quantity|qty|amount|number|copies)$/), part = heads.map((h, i) => /^(section|board|zone|categor(y|ies)|type of board|commander|sideboard|maybeboard)$/.test(h) ? i : -1).filter((i) => i >= 0);
  if (name < 0 || heads.length < 2) return null;
  const lines = [], odd = [];
  for (const l of all.slice(1)) {
    const c = cells(l, by[0]); if (!c[name]) { odd.push(l.trim()); continue; }
    const said = part.map((i) => /^(true|yes|1|x)$/i.test(c[i] ?? "") ? heads[i] : /^(false|no|0)?$/i.test(c[i] ?? "") ? "" : c[i]).filter(Boolean).join(","), out = /side ?board|maybe ?board|considering|token/i.test(said);
    lines.push({ n: n < 0 ? 1 : /^\d+$/.test(c[n] ?? "") ? +c[n] : 1, name: c[name].replace(/[\u2018\u2019]/g, "'"), lead: !out && /\bcommanders?\b/i.test(said), out, side: /side/i.test(said), block: out ? "side" : 0 });
  }
  return { name: "", lines, odd };
}
const KIND = /^(deck|decklist|main|main ?board|main ?deck|the \d+|creatures?|artifacts?|enchantments?|instants?|sorcer(y|ies)|planeswalkers?|battles?|lands?|basic lands?|nonbasic lands?|spells?|other( spells)?|companions?)$/i;
/** The lines of a list: {name (of the deck), lines: [{n, name, lead, out, block}], odd: [lines that say nothing]}. `known`: the card of this name, or nothing. */
export function read(text, known = () => false) {
  const lines = [], odd = []; let name = "", bracket = 0, part = "", block = 0, about = false, fresh = true;
  text = text.replace(/^\uFEFF/, "").slice(0, 200000);
  // the file of Magic Online (.dek)
  if (/<Cards\s/.test(text)) {
    const un = (s) => s.replace(/&(amp|quot|apos|lt|gt|#\d+);/g, (_, x) => ({ amp: "&", quot: "\"", apos: "'", lt: "<", gt: ">" })[x] ?? String.fromCharCode(x.slice(1)));
    for (const [t] of text.matchAll(/<Cards\s[^>]*>/g)) { const a = (k) => un(t.match(new RegExp(`\\b${k}="([^"]*)"`, "i"))?.[1] ?? ""); if (a("Name")) lines.push({ n: +a("Quantity") || 1, name: a("Name"), side: a("Sideboard") === "true", out: a("Sideboard") === "true", block: +(a("Sideboard") === "true") }); }
    return { name, lines, odd };
  }
  const csv = table(text); if (csv) return csv;
  for (const raw of text.split(/\r\n|\r|\n/)) {
    if (raw.length > 400) { odd.push(raw.slice(0, 100)); continue; }   // (no card, and the patterns below would take minutes over a whole file in one line)
    let s = raw.replace(/[\u00a0\u2000-\u200b\t]/g, " ").replace(/[\u2018\u2019]/g, "'").trim();
    if (!s) { block++; fresh = true; about = false; if (part === "lead" && lines.at(-1)?.lead) part = ""; continue; }
    if (/^about$/i.test(s)) { about = true; continue; }
    let m = s.match(/^name\s*=\s*(.+)$/i) ?? (about ? s.match(/^name\s+(.+)$/i) : null); if (m) { name = m[1].trim(); continue; }
    if ((m = s.match(/^bracket\s*[=:]\s*([1-5])$/i))) { bracket = +m[1]; continue; }
    if (part === "metadata" && /^\w+\s*=/.test(s)) continue;
    // headings: "Commander", "[Main]", "Creatures (25)", "// Sideboard", "## Lands", "SIDEBOARD:"
    const h = s.replace(/^(\/\/|#+)\s*/, "").replace(/^\[(.*)\]$/, "$1").replace(/^[*_=-]+\s*|\s*[*_=-]+$/g, "").replace(/\s*[[(]?\d+( cards?)?[)\]]?\s*:?$/i, "").replace(/\s*:$/, "").trim(), bare = !/^\d/.test(s) && !/^SB:/i.test(s);
    if (bare && (OUT.test(h) || LEAD.test(h) || KIND.test(h) || /^metadata$/i.test(h))) { part = OUT.test(h) ? "out" : LEAD.test(h) ? "lead" : /^metadata$/i.test(h) ? "metadata" : /^companion/i.test(h) ? "out" : "main"; block++; fresh = true; continue; }
    if (/^(\/\/|#)/.test(s)) continue;
    let out = part === "out", lead = part === "lead", side = part === "out" && /^s/i.test(h);
    if ((m = s.match(/^(SB|sideboard|maybe ?board|considering|tokens?):\s*/i))) { out = true; side = /^s/i.test(m[1]); s = s.slice(m[0].length); }
    // "Commander: Name", "Commander: Name / Name"
    if ((m = s.match(/^(commanders?|command zone|general)\s*:\s*/i))) {
      lead = true; out = side = false; s = s.slice(m[0].length);
      const two = s.split(/\s+(?:\/+|&|\+|and)\s+/); if ((!known(s) || s.includes("/")) && two.length === 2 && two.every((x) => known(x)) && known(two[0]) !== known(two[1])) { for (const name of two) lines.push({ n: 1, name, lead, out, side, block }); fresh = false; continue; }
    }
    // "1. Name" (a number of the line, not of copies), "- 1 Name", "x2 Name", "(2) Name"
    if (!known(s)) s = s.replace(/^[-*\u2022\u2013\u00b7+]\s+/, "").replace(/^\d+[.)]\s+(?=\D)/, "1 ").replace(/^\d+[.)]\s+(?=\d)/, "").replace(/^x\s?(\d+)\s+/i, "$1 ").replace(/^[([](\d+)[)\]]\s+/, "$1 ");
    m = s.match(/^(\d+)\s*x?\s+(.*)$/i) ?? s.match(/^(\d+)x(.*)$/i); let n = 1, t = s;
    if (m) { n = +m[1]; t = m[2]; }
    // what stands behind the name: "*CMDR*", "[Commander{top}]", "# !Commander", "(C21) 263", "*F*", "^Have,#37d67a^", "#tag", "|BLC|1", "[C21#263]"
    if (/\*CMDR\*|#\s*!?commander\b|\[[^\]]*\bcommander\b[^\]]*\]/i.test(t)) lead = true;
    if (/\[[^\]]*(maybeboard|sideboard|\{noDeck\})[^\]]*\]/i.test(t)) out = true;
    t = t.replace(/^\[[^\]]*\]\s*/, "").split("|")[0].replace(/\s+#.*$/, "").replace(/\s*\^[^^]*\^?/g, "").replace(/\s*\*[^*]{1,12}\*/g, "").replace(/\s*\[[^\]]*\]/g, "").replace(/\s*<[^>]*>/g, "").trim();
    if (!known(t)) t = t.replace(/\s*\([A-Za-z0-9]{2,6}\)(\s+[\w★†-]+)?(\s+(foil|etched|F|E))?\s*$/i, "").trim();
    if (!m && !known(t)) {
      if ((m = t.match(/^(.+?)\s+x?(\d{1,2})$/i)) && known(m[1])) { t = m[1]; n = +m[2]; }
      // a heading of somebody's own ("Ramp") or something else
      else { if (fresh) { if (part === "out" || part === "lead") part = ""; } odd.push(raw.trim()); continue; }
    }
    if (!t) { odd.push(raw.trim()); continue; }
    fresh = false;
    lines.push({ n, name: t, lead, out, side, block: out ? "side" : block });
  }
  return { name, bracket, lines, odd };
}

const partners = (a, b) => {
  const p = a.about.p, q = b.about.p; if (!p || !q) return false;
  return p === `with ${b.name}` || q === `with ${a.name}` || p === q && !/^with |^(Choose|Background|Doctor)/.test(p) || [p, q].sort().join() === "Background,Choose a Background" || [p, q].sort().join() === "Doctor,Doctor's companion";
};
const and = (l) => l.length > 1 ? `${l.slice(0, -1).join(", ")} and ${l.at(-1)}` : l[0] ?? "";
const some = (l, k = 6) => l.length > k ? `${l.slice(0, k).join(", ")} and ${l.length - k} more` : and(l);
/** Reads a list: {name, commander, partner, cards: {name: n}, size, leads: [who could be the commander], problems: [{text, stop}], unknown, left, odd, colors, exact, near, blank, bracket: what the list itself says, or 0}.
 *  `lost`: the names that nobody knows, as many as the deck has room for: they are kept with it, and something stands in for them (`fill`, one of FILLS; without anything missing it is the default). `size` counts them then.
 *  `commander`: ["name", "partner"] chosen by a person. A problem with `stop` has to be solved before the deck can play. */
export function build(lib, text, { commander = null, name = "", fill = FILL } = {}) {
  const r = read(text, (s) => lib.find(s)), problems = [], unknown = [], say = (text, stop = false) => problems.push({ text, stop });
  const all = r.lines.map((l) => ({ ...l, id: lib.find(l.name) }));
  let main = all.filter((l) => !l.out), leads = all.filter((l) => l.lead && !l.out);
  // (what was meant is only looked for with the first ones: a list with many such names is in another language, or none)
  const seen = new Set(); for (const l of main) if (!l.id && !seen.has(l.name)) { seen.add(l.name); unknown.push({ name: l.name, n: l.n, like: unknown.length < 12 ? lib.like(l.name) : [] }); }
  main = main.filter((l) => l.id); leads = leads.filter((l) => l.id);
  const card = new Map(); const C = (n) => card.get(n) ?? card.set(n, lib.card(n)).get(n);
  const can = (n) => !!C(n).about.c, fits = (l) => main.every((m) => [...C(m.id).colors].every((c) => l.some((x) => C(x).colors.includes(c))));
  let guess = false, chosen = commander?.filter(Boolean).map((n) => lib.find(n)).filter(Boolean) ?? [];
  if (!chosen.length) chosen = [...new Set(leads.map((l) => l.id))];
  if (!chosen.length && all.length) {
    // nobody says so: the first card of the list, or the last ones behind an empty line (as Magic Online has it), or the only one whose colours fit
    const end = all.filter((l) => l.block === all.at(-1).block && l.id), side = end.length < 3 && end.length < all.length && end.every((l) => can(l.id)) ? end.map((l) => l.id) : [];
    const first = main.slice(0, 2).map((l) => l.id), pair = first.length === 2 && first.every(can) && partners(C(first[0]), C(first[1])) ? first : [];
    const tries = [pair, side, first.slice(0, 1), ...main.filter((l) => l.id !== first[0]).map((l) => [l.id])].filter((l) => l.length && l.every(can));
    chosen = tries.find(fits) ?? tries[0] ?? []; guess = chosen.length > 0;
    if (side.length && chosen === side) main.push(...end.filter((l) => l.out));
  }
  const left = all.filter((l) => l.out && !main.includes(l)).reduce((a, l) => a + l.n, 0);
  const cards = {}; for (const l of main) cards[l.id] = (cards[l.id] ?? 0) + l.n;
  // (a commander of the sideboard or chosen by hand may be missing among the others)
  for (const n of chosen.slice(0, 2)) if (cards[n] > 1) cards[n]--; else delete cards[n];
  const [lead, second = null] = chosen, size = Object.values(cards).reduce((a, b) => a + b, 0) + Math.min(2, chosen.length);
  const names = [...new Set([...chosen, ...Object.keys(cards)])], colors = [...WUBRG].filter((c) => chosen.some((n) => C(n).colors.includes(c))).join("");
  if (!r.lines.length) say("No cards in this text. A list has a number and a name on each line, like “1 Sol Ring”.", true);
  else if (!lead) say("No commander. Put “Commander” on a line above it, or choose it here.", true);
  if (chosen.length > 2) say(`${chosen.length} commanders: ${and(chosen)}. Two at most.`, true);
  for (const n of chosen.slice(0, 2)) if (!can(n)) say(`${n} can’t be a commander.`);
  if (chosen.length === 2 && !partners(C(lead), C(second))) say(`${lead} and ${second} can’t be commanders together: they aren’t partners.`);
  // (a name that would be read as another one the next time is left out)
  const lost = {}; let room = 100 - size, gone = 0;
  for (const u of unknown) { const n = u.name.slice(0, 60).trim(), k = Math.min(u.n, room); if (k > 0 && !Object.hasOwn(lost, n) && read(`Deck\n1 ${n}`).lines[0]?.name === n) { lost[n] = k; room -= k; gone += k; } }
  if (!FILLS.includes(fill) || !gone && !names.some((n) => C(n).state === "blank" && !chosen.includes(n))) fill = FILL;
  const total = size + (fill === "blanks" ? 0 : gone), all1 = gone === unknown.reduce((a, u) => a + u.n, 0);
  if (unknown.length) say(`${unknown.length === 1 ? "A name" : `${unknown.length} names`} we don’t know: ${some(unknown.map((u) => `“${u.name.length > 60 ? `${u.name.slice(0, 60)}…` : u.name}”`))}. ${fill === "blanks" || !gone ? `${unknown.length === 1 ? "It is" : "They are"} left out.` : all1 ? gone === 1 ? "A cycler stands in for it." : "Cyclers stand in for them." : "Cyclers stand in for them, up to 100 cards."}`);
  if (r.lines.length && total !== 100) say(total < 100 ? `${total} card${total === 1 ? "" : "s"}: ${100 - total} ${100 - total === 1 ? "is" : "are"} missing.` : `${total} cards: ${total - 100} too many.`, size < 40 || size > 250);
  if (r.lines.length && size < 40) say(`A deck needs at least 40 cards${gone ? " that we know" : ""} to play here.`, true);
  if (size > 250) say("A deck can have 250 cards at most here.", true);
  const basic = (n) => C(n).type.startsWith("Basic "), many = Object.entries(cards).filter(([n, k]) => k + chosen.includes(n) > (basic(n) ? 1e9 : { 1: 1e9 }[C(n).about.n] ?? C(n).about.n ?? 1));
  if (many.length) say(`More than one copy of ${some(many.map(([n]) => n))}.`);
  const out = lead ? names.filter((n) => [...C(n).colors].some((c) => !colors.includes(c))) : [];
  if (out.length) say(`Outside the commander’s colours (${colors ? and([...colors].map((c) => COLORS[c])) : "none"}): ${some(out)}.`);
  const ban = names.filter((n) => lib.banned.has(n)); if (ban.length) say(`Banned in Commander: ${some(ban)}.`);
  const count = (s) => names.filter((n) => C(n).state === s), copies = (l) => l.reduce((a, n) => a + (cards[n] ?? 0) + (chosen.slice(0, 2).includes(n) ? 1 : 0), 0), list = (s) => { const l = count(s); return { n: copies(l), cards: l.map((n) => ({ name: n, why: C(n).why, ...(s === "part" ? { missing: C(n).missing } : {}) })) }; };
  return { name: name || r.name || (lead ? chosen.slice(0, 2).map((n) => n.split(/, | of /)[0]).join(" & ") : ""), commander: lead, partner: second, guess, cards, lost, fill, size: total, leads: [...new Set([...chosen, ...names.filter(can)])], problems, unknown, left, odd: r.odd, colors, bracket: r.bracket ?? 0,
    hollow: chosen.slice(0, 2).filter((n) => !C(n).able), halved: chosen.slice(0, 2).filter((n) => !C(n).able && C(n).state === "part"), exact: list("exact"), near: list("near"), part: list("part"), blank: list("blank"), stop: problems.some((p) => p.stop) };
}

/** What can stand in for the cards that don't work here yet, the default first, with the words for it: a basic land for a land or what makes mana, and for the rest a card with nothing but cycling {1};
 *  such a cycler for each; or they stay what is left of them. */
export const FILLS = ["mix", "cyclers", "blanks"], FILL = FILLS[0];
export const FILL_WORDS = {
  mix: ["Basics and cyclers", "A missing land or mana source becomes a basic land, any other card a cycler: pay {1}, discard it, draw a card."],
  cyclers: ["Cyclers only", "Every missing card becomes a cycler: pay {1}, discard it, draw a card."],
  blanks: ["Leave them blank", "They stay in the deck at their cost: lands make mana, creatures are plain bodies, the rest does nothing."],
};
const way = (d) => FILLS.includes(d.fill) ? d.fill : FILL, count = (o) => Object.values(o ?? {}).reduce((a, b) => a + b, 0);

// ---- asking for missing cards
/** Where an issue is opened, and how long the address may get (GitHub answers 414 from some 8,000 characters on). */
const ISSUES = "https://github.com/JeppeHagedorn/edh-pod-sim/issues/new", LONGEST = 6000;
/** A new issue with the names of a deck's missing cards filled in, and of those that lack a line: nothing else about the deck, and no name that we don't know (it may be anything). "" if there is none.
 *  What doesn't fit is only counted. */
export function wish(d) {
  const blank = d.blank.cards.map((c) => c.name), part = d.part.cards.map((c) => c.name), all = [...blank, ...part];
  if (!all.length) return "";
  const url = (k) => {
    const l = all.slice(0, k), a = l.filter((n) => blank.includes(n)), b = l.filter((n) => !blank.includes(n)), list = (t, x) => x.length ? `${t}\n\n${x.map((n) => `- ${n}`).join("\n")}\n` : "";
    const title = `Cards wanted: ${all.slice(0, 3).join(", ")}${all.length > 3 ? ` and ${all.length - 3} more` : ""}`;
    const body = [list("These cards don’t work yet:", a), list("These work but for a line:", b), k < all.length ? `And ${all.length - k} more.\n` : ""].filter(Boolean).join("\n");
    return `${ISSUES}?${new URLSearchParams({ title, body })}`;
  };
  let k = all.length;
  while (k > 1 && url(k).length > LONGEST) k--;
  return url(k);
}

// ---- what missing cards mean for a win rate: measured (README, "Any deck"), and decided only here.
// `d` is what `build` gives, or a deck of the page ({commander, partner, size, hollow, halved, blanks, part, lost, fill}).
/** So much of a missing card is one that lacks only a line. Measured 0.10 (-0.05 to 0.23) of how far a stand-in puts the deck off, on cards that lost a line on purpose, and a third by how much single decks differ (tools/partial_cost.py, README). */
export const PART = 1 / 3;
/** More missing cards than this, and a deck gets no win rate: more was never measured, and blanks are too weak by then. */
export const MOST = { mix: 15, cyclers: 15, blanks: 10 };
/** {n: cards that don't work here, lead: commanders among them, rest: those that something can stand in for, of: cards in all, part: cards that lack only a line, much: what all of it counts together} */
export function missing(d) {
  const lost = count(d.lost), n = ((d.blanks ?? d.blank)?.n ?? 0) + lost, lead = (d.hollow?.length ?? 0) - (d.halved?.length ?? 0), part = d.part?.n ?? 0;
  return { n, lead, rest: n - lead, of: d.size + (way(d) === "blanks" ? lost : 0), part, much: n + PART * part };
}
/** Why the page gives no win rate for this deck by itself, in words, or "": its commander doesn't work, or too many cards don't. Such decks won 6% where the whole ones won 24%, and not even
 *  their order was the same. A deck without missing cards is never meant. */
export function misleads(d) {
  const { n, of, rest, part, much } = missing(d), l = d.hollow ?? [], half = d.halved ?? [], most = MOST[way(d)], lines = part ? `${n ? " and " : ""}${part} ${n ? "more " : `of its ${of} cards `}lack${part > 1 ? "" : "s"} a line` : "";
  if (!l.length && much <= most) return "";
  if (!l.length) return `${n ? `${n} of its ${of} cards don’t work here yet`.replace(/^1 (.*) don’t/, "1 $1 doesn’t") : ""}${lines}${much > MOST[FILL] ? "" : ", too many to leave them blank"}`;
  const which = l.length > 1 ? `its commanders (${and(l)})` : `${d.partner ? "one of its commanders" : "its commander"} (${l[0]})`, others = rest > 0 ? `neither do${rest > 1 ? "" : "es"} ${rest} other card${rest > 1 ? "s" : ""}` : "";
  // (a commander that lacks a line isn't the one that the deck was made for)
  if (half.length === l.length) return `${which} lack${l.length > 1 ? "" : "s"} a line here${rest > 0 ? `, and ${rest} other card${rest > 1 ? "s don’t" : " doesn’t"} work yet` : ""}`;
  return `${which} do${l.length > 1 ? "" : "es"}n’t ${half.length ? "fully " : ""}work here yet${others ? `, and ${others}` : ""}`;
}
/** How far the missing cards alone can put a win rate off, in points: {points: either way, low: too low by, measured}. */
export function margin(d) {
  const { n, much } = missing(d), measured = !misleads(d);
  return { points: measured ? 1.5 * Math.sqrt(much) : 0, low: measured && way(d) === "blanks" ? n / 3 : 0, measured };
}
const round = (x) => x < 1 ? "less than a point" : `about ${Math.round(x)} point${Math.round(x) > 1 ? "s" : ""}`;
/** The same next to a number: `noise` is the 95% interval of the games, in points. "" for a deck with everything. */
export function doubt(d, noise) {
  const { n, part } = missing(d), m = margin(d), blanks = way(d) === "blanks"; if (!n && !part) return "";
  const luck = `±${noise.toFixed(1)} for chance`, s = (k) => k > 1 ? "s" : "", lines = part ? `${part} card${s(part)} without a line` : "";
  return !m.measured ? `${luck}; how far ${[n && `the ${n} missing card${s(n)}`, lines && `the ${lines}`].filter(Boolean).join(" and ")} put${n + part > 1 ? "" : "s"} it off isn’t known` : `${luck}, ±${m.points.toFixed(1)} for ${[n && `${n} ${blanks ? "blank" : "stand-in"}${s(n)}`, lines].filter(Boolean).join(" and ")}${m.low ? `; ${round(m.low)} too low` : ""}`;
}
/** The same in a sentence; `what`: who does it, where no sentence about the missing cards stands before it. */
export function drift(d, what = "That") {
  const { n, part } = missing(d), m = margin(d); if (!n && !part) return "";
  return !m.measured ? "The deck is likely better than its result." : m.low ? `${what} make${/s$/.test(what) ? "" : "s"} its win rate ${round(m.low)} too low, give or take ${Math.round(m.points)}.` : `${what} can put its win rate off by ${round(m.points)}, on top of chance.`;
}
/** The stand-ins that a deck of the page has (`deal`: what is shuffled). */
const stands = (d) => Object.keys(d.deal ?? {}).map(standsIn).filter(Boolean);
/** How many cards of `who`'s deck (one of the page) are missing, what takes their place, and what that does to its win rate (`rate`: if one is shown). */
export function remark(d, who, rate = true) {
  const { n, lead, rest, of, part } = missing(d), one = n === 1; if (!n && !part) return "";
  const lines = part ? `${n ? `${part} more` : `${part} of ${who}’s ${of} cards`} work${part > 1 ? "" : "s"} but for a line${d.halved?.length ? `, its commander${d.halved.length > 1 ? "s" : ""}${part > d.halved.length ? " among them" : ""}` : ""}.` : "", end = rate ? ` ${drift(d)}` : ""; if (!n) return lines + end;
  const l = stands(d), basics = l.filter((s) => s.as !== "Cycler").length, by = [basics && (rest === 1 ? "a basic land" : "basic lands"), basics < l.length && (rest === 1 ? "a cycler" : "cyclers")].filter(Boolean).join(" and ");
  const instead = !rest ? "" : way(d) === "blanks" ? ` and stay${one ? "s" : ""} blank` : `; ${by} take${rest === 1 ? "s" : ""} ${rest < n ? `the place of the other${rest > 1 ? "s" : ""}` : one ? "its place" : "their place"}`;
  return `${n} of ${who}’s ${of} cards${lead ? `, its commander${lead > 1 ? "s" : ""}${n > lead ? " among them" : ""},` : ""} ${one ? "doesn’t" : "don’t"} work here yet${instead}.${lines && ` ${lines}`}${end}`;
}

/** The creature type that most of a deck's creatures have, a commander counted three times: for cards that say "choose a creature type". The same as `tribe_of` in tools/from_forge.py
 *  (tools/test_deck.mjs compares them). `cards`: [type line, how many]. */
export function tribe(cards) {
  const n = new Map(); let best = "";
  for (const [type, k] of cards) { const [l, subs = ""] = type.split(" — "); if (l.split(" ").includes("Creature")) for (const t of subs.split(" ").filter(Boolean)) n.set(t, (n.get(t) ?? 0) + k); }
  for (const t of [...n.keys()].sort()) if (!best || n.get(t) > n.get(best)) best = t;
  return best;
}
const BASICS = { W: "Plains", U: "Island", B: "Swamp", R: "Mountain", G: "Forest", C: "Wastes" };
/** (By name: in whatever order a list has them, the same cards get the same stand-ins, and the engine plays the same games.) */
const byName = (cards) => Object.entries(cards).sort((a, b) => a[0] < b[0] ? -1 : 1);
/** What a stand-in is and what it is for, by its name ("Forest (for Amonkhet Raceway)", "Cycler (for ...)"): {as, of}; null for every other card. */
export function standsIn(name) { const m = /^(Cycler|Plains|Island|Swamp|Mountain|Forest|Wastes) \(for (.+)\)$/.exec(name); return m && { as: m[1], of: m[2] }; }
/** The stand-ins of a deck: [{name, as, of (the card), n, oracle, entry}]. Never for a commander; the names that nobody knows (`lost`) get cyclers. */
export function fillers(lib, d, fill = way(d)) {
  if (!FILLS.includes(fill)) throw new Error(`fill: ${FILLS.join(", ")}`);
  if (fill === "blanks") return [];
  const all = byName(d.cards).map(([n, k]) => [lib.card(n), k]), lost = all.filter(([c]) => c.state === "blank"), land = (c) => /\bLand\b/.test(c.type), out = [];
  // the colour that the spells ask for most, for each source that there is
  const own = [...(d.colors || "C")], asks = Object.fromEntries(own.map((c) => [c, .01])), has = Object.fromEntries(own.map((c) => [c, 1]));
  for (const [c, k] of [...all.filter((x) => !lost.includes(x)), ...[d.commander, d.partner].filter(Boolean).map((n) => [lib.card(n), 3])]) for (const x of own) {
    const makes = [...(c.entry?.mana ?? [])].map((m) => m.c ?? "").join("");
    if (!land(c)) asks[x] += k * (c.cost.split(x).length - 1);
    if (makes.includes("any") || makes.includes(x) || c.type.split(" ").includes(BASICS[x])) has[x] += k;
  }
  const add = (of, k, basic) => out.push({ name: `${basic ? BASICS[basic] : "Cycler"} (for ${of})`, as: basic ? BASICS[basic] : "Cycler", of, n: k, ...(basic
    ? { oracle: { cost: "", type: `Basic Land${basic === "C" ? "" : ` — ${BASICS[basic]}`}`, text: `{T}: Add {${basic}}.` }, entry: { blank: true, note: `stands in for ${of}, which doesn’t work here yet` } }
    : { oracle: { cost: "", type: "Card", text: "{1}, Discard this card: Draw a card." }, entry: { blank: true, filler: true, needs: "no_cost", cycle: "{1}", cycle_do: [{ do: "draw" }], note: `stands in for ${of}, which doesn’t work here yet` } }) });
  for (const [c, k] of lost) {
    if (fill === "cyclers" || !land(c) && !c.entry?.mana?.length) { add(c.name, k); continue; }
    const best = own.reduce((a, b) => asks[b] / has[b] > asks[a] / has[a] ? b : a); has[best] += k; add(c.name, k, best);
  }
  for (const [n, k] of byName(d.lost ?? {})) add(n, k);
  return out;
}
/** The deck file for the engine: like data/decks, and under "with" everything about the cards that aren't in data/cards.
 *  `fill` (FILLS; else what the deck says): then "filled" has the name of the card behind each stand-in. */
export function file(lib, d, fill = way(d)) {
  const stand = fillers(lib, d, fill), gone = new Set(stand.map((s) => s.of));
  const all = [d.commander, d.partner, ...byName(d.cards).map((x) => x[0])].filter(Boolean).map((n) => lib.card(n)), oracle = {}, cards = {}, tokens = {};
  const walk = (x) => { if (typeof x === "string") { const t = Object.hasOwn(lib.tokens, x) && lib.tokens[x]; if (t && !Object.hasOwn(tokens, x)) { tokens[x] = t; walk(t); } } else if (x && typeof x === "object") Object.values(x).forEach(walk); };
  for (const c of all) if (!c.ours && !(gone.has(c.name) && Object.hasOwn(d.cards, c.name) && c.name !== d.commander && c.name !== d.partner)) {
    const [power, toughness] = c.pt.split("/");
    oracle[c.name] = { cost: c.cost, type: c.type, ...(c.pt ? { power, toughness } : {}), text: c.text };
    if (c.entry) { cards[c.name] = c.state === "blank" ? { ...c.entry, note: c.why } : c.entry; walk(c.entry); }
  }
  for (const s of stand) { oracle[s.name] = s.oracle; cards[s.name] = s.entry; }
  const list = [...Object.entries(d.cards).filter(([n]) => !gone.has(n)), ...stand.map((s) => [s.name, s.n])];
  return { name: d.name, commander: d.commander, ...(d.partner ? { partner: d.partner } : {}), kind: "added", tribe: tribe([...Object.entries(d.cards).map(([n, k]) => [lib.card(n).type, k]), ...[d.commander, d.partner].filter(Boolean).map((n) => [lib.card(n).type, 3])]), identity: d.colors, cards: Object.fromEntries(list.sort((a, b) => a[0] < b[0] ? -1 : 1)), ...(stand.length ? { fill, filled: Object.fromEntries(stand.map((s) => [s.name, s.of])) } : {}), with: { oracle, tokens, cards } };
}

/** What the rules of the brackets demand (the same as `rules` of tools/brackets.py): {floor, why, ask, changers}. */
export function demands(lib, d) {
  const b = lib.brackets, front = (n) => n.split(" // ")[0], kind = Object.fromEntries(Object.entries(b.game_changers.cards).map(([n, k]) => [front(n), k]));
  const names = [d.commander, d.partner, ...Object.keys(d.cards)].filter(Boolean), about = (n) => lib.at(n)[5] || {};
  const gc = names.filter((n) => kind[front(n)]), fast = gc.filter((n) => kind[front(n)] === "fast mana"), extra = names.filter((n) => about(n).x);
  const combos = Object.values(b.combos.decks).flat().filter((c, i, l) => !c.needs && c.cards.every((n) => names.includes(n)) && l.findIndex((x) => x.cards.join() === c.cards.join()) === i);
  // whether a combo is meant is its owner's word, and only the decks of the page have one: of an added deck it is asked
  const ours = d.kind && d.kind !== "added", meant = ours ? combos.filter((c) => c.intended) : [];
  let floor = 1, why = [];
  for (const x of b.brackets) {
    const over = (l, most) => most != null && l.length > most, broken = [];
    if (over(gc, x.game_changers)) broken.push(`${gc.length} Game Changer${gc.length > 1 ? "s" : ""}: ${gc.join(", ")}`);
    if (over(fast, x.fast_mana)) broken.push(`fast mana: ${fast.join(", ")}`);
    if (over(extra, x.extra_turns)) broken.push(`${extra.length} cards for extra turns: ${extra.join(", ")}`);
    if (meant.length && !x.two_card_combos) broken.push(`two-card combos: ${meant.map((c) => c.cards.join(" + ")).join("; ")}`);
    if (!broken.length) break;
    floor = x.n + 1; why = broken;
  }
  const ask = combos.filter((c) => !ours || c.intended == null).map((c) => `bracket 4 if meant as a combo: ${c.cards.join(" + ")}`);
  const has = new Set(names), told = Object.values(b.combos.decks).flat().map((c) => c.cards.map(front).sort().join("|"));
  const pairs = lib.pairs.filter(([x, y]) => has.has(x) && has.has(y) && !told.includes(`${x}|${y}`));
  if (pairs.length) ask.push(`bracket 4 if the deck is meant to win with ${pairs.length > 1 ? "one of these pairs" : "this pair"} (Commander Spellbook lists ${pairs.length > 1 ? "them as combos" : "it as a combo"}): ${pairs.slice(0, 5).map((c) => c.join(" + ")).join("; ")}${pairs.length > 5 ? ` and ${pairs.length - 5} more` : ""}`);
  if (extra.length === 1) ask.push(`one card for an extra turn is fine unless it comes back again and again: ${extra[0]}`);
  return { floor, why, ask: [...ask, ...names.filter((n) => about(n).l).map((n) => `mass land denial? ${n}`)], changers: gc };
}

/** All cards but the commanders, with the names that nobody knows: what is kept and sent. */
export const whole = (d) => ({ ...d.cards, ...d.lost });
/** The list as text, and as short as it can be for a link. */
export const listed = (d) => ["Commander", ...[d.commander, d.partner].filter(Boolean).map((n) => `1 ${n}`), "", "Deck", ...byName(whole(d)).map(([n, k]) => `${k} ${n}`)].join("\n");
/** A name for the engine that is the same wherever the same list is added; what stands in for its missing cards counts too, unless it is the default. */
export function slug(d) {
  let a = 0xdeadbeef, b = 0x41c6ce57;
  for (const c of listed(d) + (way(d) === FILL ? "" : `\n${d.fill}`)) { const x = c.codePointAt(0); a = Math.imul(a ^ x, 2654435761); b = Math.imul(b ^ x, 1597334677); }
  a = Math.imul(a ^ a >>> 16, 2246822507) ^ Math.imul(b ^ b >>> 13, 3266489909); b = Math.imul(b ^ b >>> 16, 2246822507) ^ Math.imul(a ^ a >>> 13, 3266489909);
  return "my" + (4294967296 * (2097151 & b) + (a >>> 0)).toString(36).padStart(11, "0");
}
