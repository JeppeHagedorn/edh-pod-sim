// A deck out of a pasted list: names looked up in the library (data/library, tools/library.py), checked by the rules of Commander, and turned into
// a deck file for the engine that brings its cards along. No page in here: tools/deck.mjs and the tests use it too.
/** What a name is looked up by: letters and digits only (the same as in tools/library.py). */
export const key = (s) => s.toLowerCase().replace(/æ/g, "ae").replace(/œ/g, "oe").normalize("NFD").replace(/[^a-z0-9]/g, "");
const WUBRG = "WUBRG";
export const COLORS = { W: "white", U: "blue", B: "black", R: "red", G: "green" };

/** The library: `works`, `blanks`, `names` as in data/library; `oracle`: facts of the cards made by hand, `hand`: their entries, `brackets`: data/brackets.json. */
export class Library {
  constructor({ works, blanks, names, combos, oracle, hand, brackets }) {
    Object.assign(this, { works: works.cards, tokens: works.tokens, blanks: blanks.cards, why: blanks.why, names, oracle, hand, brackets, forge: works.forge, pairs: combos.pairs });
    for (const o of [this.works, this.blanks, this.tokens, this.oracle, this.hand]) Object.setPrototypeOf(o, null);   // ("constructor" is no card)
    this.index = new Map(); this.liked = new Map();
    for (const l of [names.worlds, names.faces]) for (const [a, n] of Object.entries(l)) if (this.works[n] ?? this.blanks[n]) this.index.set(key(a), n);
    for (const l of [this.blanks, this.works]) for (const n in l) this.index.set(key(n), n);
    this.banned = new Set(names.banned);
  }
  /** The name of a card here, whatever it was called in a list; or undefined. */
  find(s) {
    const get = (x) => { const k = key(x); return k ? this.index.get(k) : undefined; };
    return (this.works[s] ?? this.blanks[s] ? s : undefined) ?? get(s) ?? get(s.replace(/^A-/, "")) ?? (s.includes("/") ? s.split(/\s*\/+\s*/).map(get).find(Boolean) : undefined);
  }
  /** {name, cost, type, pt, text, colors: identity, about, entry, note, state: "exact" | "near" | "blank", why} */
  card(n) {
    const c = this.works[n] ?? this.blanks[n], o = c[6] === 0 ? this.oracle[n] : null, e = c[6] === 0 ? this.hand[n] : c[6];
    const blank = !this.works[n] || !!e?.blank;
    return { name: n, cost: o ? o.cost ?? "" : c[0], type: o ? o.type : c[1], pt: o ? (o.power != null ? `${o.power}/${o.toughness}` : "") : c[2], text: (o ? o.text : c[3]) || "", colors: c[4], about: c[5] || {}, entry: e, ours: !!o,
      state: blank ? "blank" : e?.note ? "near" : "exact", why: blank ? c[7] != null ? this.why[c[7]] : e?.note : e?.note ?? "" };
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
 *  `commander`: ["name", "partner"] chosen by a person. A problem with `stop` has to be solved before the deck can play. */
export function build(lib, text, { commander = null, name = "" } = {}) {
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
  if (unknown.length) say(`${unknown.length === 1 ? "A name" : `${unknown.length} names`} we don’t know: ${some(unknown.map((u) => `“${u.name.length > 60 ? `${u.name.slice(0, 60)}…` : u.name}”`))}. ${unknown.length === 1 ? "It is" : "They are"} left out.`);
  if (r.lines.length && size !== 100) say(size < 100 ? `${size} card${size === 1 ? "" : "s"}: ${100 - size} ${100 - size === 1 ? "is" : "are"} missing.` : `${size} cards: ${size - 100} too many.`, size < 40 || size > 250);
  if (r.lines.length && size < 40) say("A deck needs at least 40 cards to play here.", true);
  if (size > 250) say("A deck can have 250 cards at most here.", true);
  const basic = (n) => C(n).type.startsWith("Basic "), many = Object.entries(cards).filter(([n, k]) => k + chosen.includes(n) > (basic(n) ? 1e9 : { 1: 1e9 }[C(n).about.n] ?? C(n).about.n ?? 1));
  if (many.length) say(`More than one copy of ${some(many.map(([n]) => n))}.`);
  const out = lead ? names.filter((n) => [...C(n).colors].some((c) => !colors.includes(c))) : [];
  if (out.length) say(`Outside the commander’s colours (${colors ? and([...colors].map((c) => COLORS[c])) : "none"}): ${some(out)}.`);
  const ban = names.filter((n) => lib.banned.has(n)); if (ban.length) say(`Banned in Commander: ${some(ban)}.`);
  const count = (s) => names.filter((n) => C(n).state === s), copies = (l) => l.reduce((a, n) => a + (cards[n] ?? 0) + (chosen.slice(0, 2).includes(n) ? 1 : 0), 0), list = (s) => { const l = count(s); return { n: copies(l), cards: l.map((n) => ({ name: n, why: C(n).why })) }; };
  return { name: name || r.name || (lead ? chosen.slice(0, 2).map((n) => n.split(/, | of /)[0]).join(" & ") : ""), commander: lead, partner: second, guess, cards, size, leads: [...new Set([...chosen, ...names.filter(can)])], problems, unknown, left, odd: r.odd, colors, bracket: r.bracket ?? 0,
    hollow: chosen.slice(0, 2).filter((n) => C(n).state === "blank"), exact: list("exact"), near: list("near"), blank: list("blank"), stop: problems.some((p) => p.stop) };
}

/** More blanks than this, and a deck gets no win rate. */
export const MOST_BLANKS = 10;
/** Why the page gives no win rate for this deck by itself, in words, or "": its commander is a blank, or too many cards are. Such decks won 6% where the whole ones won 24%, and not even
 *  their order was the same. The only place that decides it. `d`: what `build` gives, or a deck of the page ({commander, partner, size, hollow, blanks}); one without blanks is never meant. */
export function misleads(d) {
  const n = (d.blanks ?? d.blank)?.n ?? 0, l = d.hollow ?? [], more = n - l.length;
  if (!l.length && n <= MOST_BLANKS) return "";
  if (!l.length) return `${n} of its ${d.size} cards don’t work here yet`;
  return `${l.length > 1 ? `its commanders (${and(l)}) don’t` : `${d.partner ? "one of its commanders" : "its commander"} (${l[0]}) doesn’t`} work here yet${more > 0 ? `, and neither do${more > 1 ? "" : "es"} ${more} other card${more > 1 ? "s" : ""}` : ""}`;
}

/** The creature type that most of the deck's creatures have: for cards that say "choose a creature type". */
function tribe(cards) {
  const n = new Map();
  for (const [c, k] of cards) if (/\bCreature\b/.test(c.type)) for (const t of (c.type.split(" — ")[1] ?? "").split(" ").filter(Boolean)) n.set(t, (n.get(t) ?? 0) + k);
  const best = [...n].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1))[0];
  return best && best[1] >= 5 ? best[0] : "";
}
/** What can stand in for the cards that don't work here yet: they stay blanks; each a card with nothing but cycling {1}; or a basic land for a land or what makes mana, and a cycler for the rest. */
export const FILLS = ["blanks", "cyclers", "mix"];
const BASICS = { W: "Plains", U: "Island", B: "Swamp", R: "Mountain", G: "Forest", C: "Wastes" };
/** The stand-ins of a deck: [{name, of (the card), n, oracle, entry}]. Never for a commander; names that nobody knows get cyclers, up to 100 cards in all. */
export function fillers(lib, d, fill = d.fill ?? "blanks") {
  if (!FILLS.includes(fill)) throw new Error(`fill: ${FILLS.join(", ")}`);
  if (fill === "blanks") return [];
  const all = Object.entries(d.cards).map(([n, k]) => [lib.card(n), k]), lost = all.filter(([c]) => c.state === "blank"), land = (c) => /\bLand\b/.test(c.type), out = [];
  // the colour that the spells ask for most, for each source that there is
  const own = [...(d.colors || "C")], asks = Object.fromEntries(own.map((c) => [c, .01])), has = Object.fromEntries(own.map((c) => [c, 1]));
  for (const [c, k] of [...all.filter((x) => !lost.includes(x)), ...[d.commander, d.partner].filter(Boolean).map((n) => [lib.card(n), 3])]) for (const x of own) {
    const makes = [...(c.entry?.mana ?? [])].map((m) => m.c ?? "").join("");
    if (!land(c)) asks[x] += k * (c.cost.split(x).length - 1);
    if (makes.includes("any") || makes.includes(x) || c.type.split(" ").includes(BASICS[x])) has[x] += k;
  }
  const add = (of, k, basic) => out.push({ name: `${of} (as ${basic ? BASICS[basic] : "cycler"})`, of, n: k, ...(basic
    ? { oracle: { cost: "", type: `Basic Land${basic === "C" ? "" : ` — ${BASICS[basic]}`}`, text: `{T}: Add {${basic}}.` }, entry: { blank: true, note: `a ${BASICS[basic]} in place of ${of}, which doesn’t work here yet` } }
    : { oracle: { cost: "", type: "Card", text: "{1}, Discard this card: Draw a card." }, entry: { blank: true, filler: true, needs: "no_cost", cycle: "{1}", cycle_do: [{ do: "draw" }], note: `only cycling in place of ${of}, which doesn’t work here yet` } }) });
  for (const [c, k] of lost) {
    if (fill === "cyclers" || !land(c) && !c.entry?.mana?.length) { add(c.name, k); continue; }
    const best = own.reduce((a, b) => asks[b] / has[b] > asks[a] / has[a] ? b : a); has[best] += k; add(c.name, k, best);
  }
  let room = 100 - all.reduce((a, [, k]) => a + k, 0) - [d.commander, d.partner].filter(Boolean).length;
  for (const u of d.unknown ?? []) { const k = Math.min(u.n, room); if (k > 0) { add(u.name.slice(0, 60), k); room -= k; } }
  return out;
}
/** The deck file for the engine: like data/decks, and under "with" everything about the cards that aren't in data/cards.
 *  `fill` (FILLS; else what the deck says): then "filled" has the name of the card behind each stand-in. */
export function file(lib, d, fill = d.fill ?? "blanks") {
  const stand = fillers(lib, d, fill), gone = new Set(stand.map((s) => s.of));
  const all = [d.commander, d.partner, ...Object.keys(d.cards)].filter(Boolean).map((n) => lib.card(n)), oracle = {}, cards = {}, tokens = {};
  const walk = (x) => { if (typeof x === "string") { const t = Object.hasOwn(lib.tokens, x) && lib.tokens[x]; if (t && !Object.hasOwn(tokens, x)) { tokens[x] = t; walk(t); } } else if (x && typeof x === "object") Object.values(x).forEach(walk); };
  for (const c of all) if (!c.ours && !(gone.has(c.name) && Object.hasOwn(d.cards, c.name) && c.name !== d.commander && c.name !== d.partner)) {
    const [power, toughness] = c.pt.split("/");
    oracle[c.name] = { cost: c.cost, type: c.type, ...(c.pt ? { power, toughness } : {}), text: c.text };
    if (c.entry) { cards[c.name] = c.state === "blank" ? { ...c.entry, note: c.why } : c.entry; walk(c.entry); }
  }
  for (const s of stand) { oracle[s.name] = s.oracle; cards[s.name] = s.entry; }
  const list = [...Object.entries(d.cards).filter(([n]) => !gone.has(n)), ...stand.map((s) => [s.name, s.n])];
  return { name: d.name, commander: d.commander, ...(d.partner ? { partner: d.partner } : {}), kind: "added", tribe: tribe(all.map((c) => [c, d.cards[c.name] ?? 1])), identity: d.colors, cards: Object.fromEntries(list.sort((a, b) => a[0] < b[0] ? -1 : 1)), ...(stand.length ? { fill, filled: Object.fromEntries(stand.map((s) => [s.name, s.of])) } : {}), with: { oracle, tokens, cards } };
}

/** What the rules of the brackets demand (the same as `rules` of tools/brackets.py): {floor, why, ask, changers}. */
export function demands(lib, d) {
  const b = lib.brackets, front = (n) => n.split(" // ")[0], kind = Object.fromEntries(Object.entries(b.game_changers.cards).map(([n, k]) => [front(n), k]));
  const names = [d.commander, d.partner, ...Object.keys(d.cards)].filter(Boolean), about = (n) => (lib.works[n] ?? lib.blanks[n])[5] || {};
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

/** The list as text, and as short as it can be for a link. */
export const listed = (d) => ["Commander", ...[d.commander, d.partner].filter(Boolean).map((n) => `1 ${n}`), "", "Deck", ...Object.entries(d.cards).sort((a, b) => a[0] < b[0] ? -1 : 1).map(([n, k]) => `${k} ${n}`)].join("\n");
/** A name for the engine that is the same wherever the same list is added. */
export function slug(d) {
  let a = 0xdeadbeef, b = 0x41c6ce57;
  for (const c of listed(d) + (d.fill && d.fill !== "blanks" ? `\n${d.fill}` : "")) { const x = c.codePointAt(0); a = Math.imul(a ^ x, 2654435761); b = Math.imul(b ^ x, 1597334677); }
  a = Math.imul(a ^ a >>> 16, 2246822507) ^ Math.imul(b ^ b >>> 13, 3266489909); b = Math.imul(b ^ b >>> 16, 2246822507) ^ Math.imul(a ^ a >>> 13, 3266489909);
  return "my" + (4294967296 * (2097151 & b) + (a >>> 0)).toString(36).padStart(11, "0");
}
