// node tools/test_deck.mjs: lists as people paste them, broken ones too, against the library (web/deck.js, data/library).
import assert from "node:assert/strict"; import fs from "node:fs"; import path from "node:path"; import { execFileSync } from "node:child_process"; import { fileURLToPath } from "node:url";
import { library } from "./deck.mjs"; import { FILL, FILLS, FILL_WORDS, MOST, PART, build, demands, doubt, drift, file, fillers, key, listed, margin, misleads, missing, read, remark, slug, standsIn, tribe, wish } from "../web/deck.js";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), ".."), lib = library(), json = (p) => JSON.parse(fs.readFileSync(path.join(root, p), "utf8"));
let n = 0; const test = (name, f) => { f(); n++; };
const SAI = json("data/decks/sai.json"), rest = Object.entries(SAI.cards), says = (d) => d.problems.map((p) => p.text).join(" | ");
const list = (line = (n, k) => `${k} ${n}`) => rest.map(([n, k]) => line(n, k)).join("\n");
const same = (d) => { assert.equal(d.commander, SAI.commander); assert.deepEqual(Object.fromEntries(Object.entries(d.cards).sort()), Object.fromEntries(rest.sort())); assert.equal(says(d), ""); assert.equal(d.size, 100); };

// ---- the ways lists are written
test("commander first", () => same(build(lib, `1 ${SAI.commander}\n${list()}`)));
test("sections", () => same(build(lib, `Commander\n1 ${SAI.commander}\n\nDeck\n${list()}\n\nSideboard\n1 Lightning Bolt`)));
test("a section for the commander alone", () => same(build(lib, `Commander\n1 ${SAI.commander}\n\n${list()}`)));
test("Moxfield", () => same(build(lib, `1 ${SAI.commander} (C21) 12 *F*\n${list((n, k) => `${k} ${n} (PLST) M19-${k} *F*`)}\n\nSIDEBOARD:\n1 Lightning Bolt (2XM) 117`)));
test("Archidekt", () => same(build(lib, `${list((n, k) => `${k}x ${n} (c21) 263 [Ramp,Draw] ^Have,#37d67a^`)}\n1x ${SAI.commander} (m19) 69 *F* [Commander{top}]\n1x Lightning Bolt (2xm) 117 [Maybeboard{noDeck}{noPrice},Ramp]`)));
test("Archidekt by category", () => same(build(lib, `Commander (1)\n1x ${SAI.commander}\n\nMy Ramp (20)\n${list((n, k) => `${k}x ${n}`)}\n\nMaybeboard (1)\n1x Lightning Bolt`)));
test("Magic Online: the commander in the sideboard", () => { same(build(lib, `${list()}\n\n1 ${SAI.commander}`)); same(build(lib, `${list()}\n\nSIDEBOARD:\n1 ${SAI.commander}`)); same(build(lib, `${list()}\nSB: 1 ${SAI.commander}`)); });
test("Magic Online's file", () => same(build(lib, `<?xml version="1.0"?><Deck><NetDeckID>0</NetDeckID>${rest.map(([n, k]) => `<Cards CatID="1" Quantity="${k}" Sideboard="false" Name="${n.replace(/&/g, "&amp;").replace(/'/g, "&apos;")}" />`).join("\n")}<Cards CatID="2" Quantity="1" Sideboard="true" Name="${SAI.commander}" /></Deck>`)));
test("Arena", () => { const d = build(lib, `About\nName My Thopters\n\nCommander\n1 ${SAI.commander} (M19) 69\n\nDeck\n${list((n, k) => `${k} ${n} (M19) 1`)}`); same(d); assert.equal(d.name, "My Thopters"); });
test("Forge", () => { const d = build(lib, `[metadata]\nName=Keen\nSet=FDC\n[Commander]\n1 ${SAI.commander}|M19|1\n[Main]\n${list((n, k) => `${k} ${n}|M19+|1`)}`); same(d); assert.equal(d.name, "Keen"); });
test("marks behind the name", () => { same(build(lib, `${list()}\n1x ${SAI.commander} *CMDR*`)); same(build(lib, `//Main\n${list((n, k) => `${k} [C21#263] ${n}`)}\n1 ${SAI.commander} # !Commander`)); });
test("no numbers, Windows line ends, tabs, any case", () => same(build(lib, `${SAI.commander}\r\n${rest.map(([n, k]) => k > 1 ? `${k}\t${n.toUpperCase()}` : n.toLowerCase()).join("\r\n")}`)));
test("one alphabet, no word about the commander: a guess, by the colours", () => { const d = build(lib, [...rest.map(([n, k]) => `${k} ${n}`), `1 ${SAI.commander}`].sort((a, b) => a.slice(2) < b.slice(2) ? -1 : 1).join("\n")); assert.ok(d.guess && d.leads.includes(SAI.commander)); assert.equal(build(lib, "1 Lightning Bolt\n1 Padeem, Consul of Innovation\n1 Satya, Aetherflux Genius\n96 Island\n1 Plains").commander, "Satya, Aetherflux Genius"); });
test("headings of kinds", () => same(build(lib, `Commander\n1 ${SAI.commander}\nCreatures (20)\n${list()}\nLands: 0`)));

test("a table (.csv)", () => {
  const q = (n) => `"${n.replace(/"/g, '""')}"`;
  const mox = build(lib, `"Count","Tradelist Count","Name","Edition","Foil"\n"1","0",${q(SAI.commander)},"m19",""\n${rest.map(([n, k]) => `"${k}","0",${q(n)},"c21","foil"`).join("\r\n")}`); same(mox); assert.ok(mox.guess);
  const part = build(lib, `Quantity;Name;Categories\n${rest.map(([n, k]) => `${k};${q(n)};Ramp`).join("\n")}\n1;${q(SAI.commander)};Commander\n1;Lightning Bolt;Maybeboard`); same(part); assert.ok(!part.guess); assert.equal(part.left, 1);
  same(build(lib, `Name\tBoard\n${SAI.commander}\tcommanders\n${rest.flatMap(([n, k]) => Array(k).fill(`${n}\tmainboard`)).join("\n")}`));
});
test("numbers of lines, bullets, x2, (2), and everything on one line", () => {
  let i = 0; same(build(lib, `Commander: ${SAI.commander}\n${rest.flatMap(([n, k]) => Array(k).fill(n)).map((n) => `${++i}. ${n}`).join("\n")}\nSIDEBOARD: 1 Lightning Bolt`));
  for (const w of [(n, k) => `- ${k} ${n}`, (n, k) => `* ${k}x ${n}`, (n, k) => `• ${k} ${n}`, (n, k) => `x${k} ${n}`, (n, k) => `(${k}) ${n}`, (n, k) => `[${k}] ${n}`]) same(build(lib, `Commander: 1 ${SAI.commander}\n${list(w)}`));
  const d = build(lib, "Commanders: Pir, Imaginative Rascal / Toothy, Imaginary Friend\n98 Forest"); assert.deepEqual([d.commander, d.partner, d.size], ["Pir, Imaginative Rascal", "Toothy, Imaginary Friend", 100]);
  assert.equal(build(lib, "Commander\n1 Alexios, Deimos of Kosmos\n\nDeck\n1 +2 Mace\n1 1996 World Champion\n97 Mountain").size, 100);
});

// ---- names
test("other names of cards", () => {
  for (const [a, b] of [["Lim-Dul's Vault", "Lim-Dûl's Vault"], ["Jotun Grunt", "Jötun Grunt"], ["Aether Vial", "Aether Vial"], ["Æther Vial", "Aether Vial"], ["sol ring", "Sol Ring"], ["Fire // Ice", "Fire"], ["Fire/Ice", "Fire"], ["Fire / Ice", "Fire"], ["Ice", "Fire"], ["Insectile Aberration", "Delver of Secrets"],
    ["Brazen Borrower // Petty Theft", "Brazen Borrower"], ["Krobus", "Academy Manufactor"], ["Snow-Covered Island", "Snow-Covered Island"], ["Wastes", "Wastes"], ["Urza’s Saga", "Urza's Saga"], ["Sol  Ring", "Sol Ring"]]) assert.equal(lib.find(a), b, a);
  assert.equal(lib.find("No Such Card At All"), undefined);
});
test("an apostrophe as word processors write it", () => assert.equal(build(lib, "1 Sai, Master Thopterist\n1 Urza’s Saga").cards["Urza's Saga"], 1));
test("two names never share a key by accident", () => { const k = new Map(); let l = []; for (const n of [...Object.keys(lib.works), ...Object.keys(lib.parts), ...Object.keys(lib.blanks)]) { if (k.has(key(n))) l.push([k.get(key(n)), n]); k.set(key(n), n); } assert.deepEqual(l.map((x) => x.join()), ["Wasteland,Waste Land"]); assert.equal(lib.find("Wasteland"), "Wasteland"); });

test("words of the language are no cards", () => { for (const w of ["constructor", "toString", "valueOf", "hasOwnProperty", "__proto__"]) { assert.equal(lib.find(w), undefined, w); assert.match(says(build(lib, `Commander\n1 ${SAI.commander}\n\nDeck\n1 ${w}\n98 Island`)), /A name we don’t know/, w); } });
test("a list in another language, or a whole file in one line, holds nobody up", () => {
  const t = Date.now(), many = build(lib, `Commander\n1 ${SAI.commander}\n\nDeck\n${Array.from({ length: 5000 }, (_, i) => `1 Zorgle Blat${i} Quuxifer`).join("\n")}`);
  assert.match(says(many), /5000 names we don’t know.*and 4994 more/); for (const c of " [(<^*a") build(lib, `1 a${c.repeat(190000)}b`);
  assert.ok(Date.now() - t < 15000, `${Date.now() - t} ms`);
});
test("names in other worlds that only Forge knows", () => { assert.equal(lib.find("Baldin, Century Herdmaster"), "E. Honda, Sumo Champion"); assert.equal(lib.find("Arvinox, the Mind Flail"), "Mind Flayer, the Shadow"); });

// ---- commanders
test("Spacecraft with a size, Vehicles, Grist", () => {
  for (const n of ["Inspirit, Flagship Vessel", "Hearthhull, the Worldseed", "Grist, the Hunger Tide", "Shorikai, Genesis Engine"]) assert.equal(says(build(lib, `1 ${n}\n99 Wastes`)), "", n);
  assert.match(says(build(lib, "Commander\n1 The Eternity Elevator\n\nDeck\n99 Wastes")), /can’t be a commander/);
});
const forests = "\n98 Forest", pair = (a, b, more = "") => build(lib, `Commander\n1 ${a}\n1 ${b}\n\nDeck\n98 ${more || "Wastes"}`);
test("two partners", () => {
  for (const [a, b] of [["Alena, Kessig Trapper", "Gilanra, Caller of Wirewood"], ["Pir, Imaginative Rascal", "Toothy, Imaginary Friend"], ["Wilson, Refined Grizzly", "Raised by Giants"], ["The Tenth Doctor", "Rose Tyler"]]) { const d = pair(a, b); assert.equal(says(d), "", `${a} + ${b}`); assert.deepEqual([d.commander, d.partner, d.size], [a, b, 100]); }
  for (const [a, b] of [["Pir, Imaginative Rascal", "Alena, Kessig Trapper"], ["Sai, Master Thopterist", "Alena, Kessig Trapper"], ["Wilson, Refined Grizzly", "Rose Tyler"]]) assert.match(says(pair(a, b)), /aren’t partners/, `${a} + ${b}`);
  const d = build(lib, `1 Alena, Kessig Trapper\n1 Gilanra, Caller of Wirewood${forests}`); assert.deepEqual([d.commander, d.partner], ["Alena, Kessig Trapper", "Gilanra, Caller of Wirewood"]);
});
test("which of two commanders is a blank", () => { const blank = (n) => lib.card(n).state === "blank"; for (const l of [["Alena, Kessig Trapper", "Gilanra, Caller of Wirewood"], ["The Tenth Doctor", "Rose Tyler"]]) assert.deepEqual(pair(...l).hollow, l.filter(blank)); assert.ok(Object.keys(lib.blanks).some((n) => lib.card(n).about.c && build(lib, `1 ${n}\n99 Wastes`).hollow[0] === n)); });
test("a commander chosen by hand", () => { const d = build(lib, `1 ${SAI.commander}\n1 Alena, Kessig Trapper${forests}`, { commander: ["Alena, Kessig Trapper"] }); assert.equal(d.commander, "Alena, Kessig Trapper"); assert.equal(d.cards[SAI.commander], 1); assert.equal(d.size, 100); });

// ---- ten kinds of broken input: a plain word about each, never an exception
const broken = [
  ["nothing", "", /No cards in this text/, true],
  ["a letter to a friend", "Hi there,\nthis is my new deck!\nSee you on Friday", /No cards in this text/, true],
  ["no commander", "1 Sol Ring\n99 Forest", /No commander/, true],
  ["short", `Commander\n1 ${SAI.commander}\n\nDeck\n60 Island`, /61 cards: 39 are missing/, false],
  ["much too long", `Commander\n1 ${SAI.commander}\n\nDeck\n500 Island`, /501 cards: 401 too many/, true],
  ["a name with a slip, and one that doesn't exist", `Commander\n1 ${SAI.commander}\n\nDeck\n1 Sol Rign\n1 Xqzzt the Unprinted\n97 Island`, /2 names we don’t know: “Sol Rign” and “Xqzzt the Unprinted”/, false],
  ["outside the colours", `Commander\n1 ${SAI.commander}\n\nDeck\n1 Lightning Bolt\n1 Swamp\n97 Island`, /Outside the commander’s colours \(blue\): Lightning Bolt and Swamp/, false],
  ["banned", `Commander\n1 ${SAI.commander}\n\nDeck\n1 Black Lotus\n1 Tinker\n97 Island`, /Banned in Commander: Black Lotus and Tinker/, false],
  ["two copies", `Commander\n1 ${SAI.commander}\n\nDeck\n2 Sol Ring\n97 Island`, /More than one copy of Sol Ring/, false],
  ["three commanders", `Commander\n1 ${SAI.commander}\n1 Alena, Kessig Trapper\n1 Gilanra, Caller of Wirewood\n\nDeck\n97 Wastes`, /3 commanders/, true],
  ["a commander that can't be one", `Commander\n1 Sol Ring\n\nDeck\n99 Wastes`, /Sol Ring can’t be a commander/, false],
  ["a page of HTML", `<!DOCTYPE html><html><body><p>${"x".repeat(9000)}</p></body></html>`, /No cards|No commander/, true],
  ["numbers of all sizes", `Commander\n1 ${SAI.commander}\n\nDeck\n0 Sol Ring\n99999999999999999999 Island\n-3 Forest`, /too many/, true],
];
for (const [name, text, want, stop] of broken) test(name, () => { const d = build(lib, text); assert.match(says(d), want); assert.equal(d.stop, stop, says(d)); });
test("why a small deck can't be saved", () => { assert.match(says(build(lib, `1 ${SAI.commander}`)), /^1 card: 99 are missing. \| A deck needs at least 40 cards/); assert.match(says(build(lib, `1 ${SAI.commander}\n400 Island`)), /250 cards at most/); });
test("what may be meant", () => assert.ok(build(lib, broken[5][1]).unknown[0].like.includes("Sol Ring")));
test("any number of Rats, seven Dwarves", () => { const d = (t) => says(build(lib, `Commander\n1 Vren, the Relentless\n\nDeck\n${t}`)); assert.equal(d("30 Relentless Rats\n69 Swamp"), ""); assert.match(build(lib, "Commander\n1 Magda, Brazen Outlaw\n\nDeck\n8 Seven Dwarves\n91 Mountain").problems[0].text, /More than one/); });

// ---- the deck file, the link's name, the brackets
test("the same deck has the same name everywhere", () => { const a = build(lib, `1 ${SAI.commander}\n${list()}`), b = build(lib, `${rest.toReversed().map(([n, k]) => `${k}x ${n}`).join("\n")}\n1 ${SAI.commander} *CMDR*`); assert.equal(slug(a), slug(b)); assert.match(slug(a), /^my[0-9a-z]{11}$/); same(build(lib, listed(a))); });
test("blanks", () => {
  const e = (n) => lib.blanks[n][6]; for (const [n, c] of Object.entries(lib.blanks)) { assert.ok(c[6].blank && lib.why[c[7]], n); if (/Creature/.test(c[1])) assert.match(c[2], /^-?\d+\/[1-9]\d*$/, n); }
  const l = Object.entries(lib.blanks).filter(([, c]) => /\bLand\b/.test(c[1])); assert.ok(l.filter(([, c]) => c[6].mana).length > l.length * .7, `${l.filter(([, c]) => c[6].mana).length} of ${l.length} blank lands make mana`); assert.ok(e(l[0][0]));
});
test("the brackets are those of tools/brackets.py", () => {
  const of = JSON.parse(execFileSync("python3", ["-c", "import sys, json; sys.path.insert(0, 'tools')\nfrom brackets import rules, shown\nprint(json.dumps({s: rules(s) for s in shown('.')}))"], { cwd: root }));
  for (const [s, r] of Object.entries(of)) { const d = demands(lib, json(`data/decks/${s}.json`)); assert.deepEqual([d.floor, d.why, d.changers], [r.floor, r.why, r.changers], s); }
});
test("the chosen creature type is the one that tools/from_forge.py guesses", () => {
  const of = JSON.parse(execFileSync("python3", ["-c", "import sys, json, pathlib; sys.path.insert(0, 'tools')\nfrom from_forge import tribe_of\no = json.load(open('data/oracle.json')); d = {p.stem: json.loads(p.read_text()) for p in pathlib.Path('data/decks').glob('*.json')}\nprint(json.dumps({s: tribe_of(x['cards'], lambda n: o[n]['type'], [c for c in (x['commander'], x.get('partner')) if c]) for s, x in d.items()}))"], { cwd: root }));
  assert.ok(Object.keys(of).length > 28 && new Set(Object.values(of)).size > 10);
  for (const [s, t] of Object.entries(of)) { const x = json(`data/decks/${s}.json`), d = build(lib, listed(x), { commander: [x.commander, x.partner] }); assert.equal(file(lib, d).tribe, t, s); }
  // no creature at all, one type more often than the other, a tie: the first in the alphabet; the commander counts three times
  assert.equal(tribe([["Artifact", 1]]), ""); assert.equal(tribe([["Creature — Elf Druid", 1], ["Creature — Elf", 1], ["Land Creature — Forest Dryad", 1]]), "Elf"); assert.equal(tribe([["Creature — Wolf", 1], ["Creature — Bear", 1]]), "Bear");
  assert.equal(file(lib, build(lib, "Commander\n1 Vren, the Relentless\n\nDeck\n2 Grizzly Bears\n97 Swamp")).tribe, "Rat");
});
test("pairs that may be a combo are asked about, never counted", () => { const d = build(lib, "Commander\n1 Vren, the Relentless\n\nDeck\n1 Exquisite Blood\n1 Sanguine Bond\n97 Swamp"), r = demands(lib, d); assert.equal(r.floor, 1); assert.match(r.ask.join(), /this pair.*Exquisite Blood \+ Sanguine Bond/); });
test("what the owners of the page's decks mean is not what a stranger means", () => { const d = build(lib, "Commander\n1 The Ur-Dragon\n\nDeck\n1 Repercussion\n1 Blasphemous Act\n97 Mountain"), r = demands(lib, d); assert.equal(r.floor, 1); assert.match(r.ask.join(), /if meant as a combo: Repercussion \+ Blasphemous Act/); });
test("extra turns, also as a card's second paragraph", () => { for (const n of ["Temporal Trespass", "Temporal Extortion", "Alchemist's Gambit", "Seedtime", "Twice Upon a Time", "Time Warp"]) assert.equal(lib.card(n).about.x, 1, n); assert.equal(demands(lib, build(lib, "Commander\n1 The Ur-Dragon\n\nDeck\n1 Time Warp\n1 Temporal Trespass\n97 Island")).floor, 4); });
test("the lists that the page offers", () => { const l = fs.readdirSync(path.join(root, "data/lists")); assert.equal(l.length, 6); for (const f of l) { const d = build(lib, fs.readFileSync(path.join(root, "data/lists", f), "utf8")); assert.equal(says(d), "", f); assert.equal(d.size, 100, f); assert.ok(d.name && !d.guess && !d.odd.length, f); } });
test("what stands in for the cards that don't work yet", () => {
  const text = "Commander\n1 Thelon of Havenwood\n\nDeck\n1 Chatterfang, Squirrel General\n1 Explore\n1 Ghost Town\n1 Xqzzt the Unprinted\n40 Forest\n55 Swamp", of = (fill) => build(lib, text, { fill }), d = of(), lost = d.blank.cards.map((c) => c.name).filter((n) => n !== d.commander);
  assert.equal(FILL, "mix"); assert.deepEqual(Object.keys(FILL_WORDS), FILLS); assert.equal(d.fill, FILL); assert.equal(of("nonsense").fill, FILL); assert.throws(() => file(lib, d, "nonsense"), /mix, cyclers, blanks/);
  assert.ok(lost.includes("Ghost Town")); assert.deepEqual(d.lost, { "Xqzzt the Unprinted": 1 }); assert.deepEqual(missing(d), { n: lost.length + 2, lead: 1, rest: lost.length + 1, of: 100, part: 0, much: lost.length + 2 });
  assert.deepEqual([d.size, of("blanks").size], [100, 99]); assert.match(says(d), /don’t know: “Xqzzt the Unprinted”\. A cycler stands in for it\./); assert.match(says(of("blanks")), /It is left out\. \| 99 cards: 1 is missing/); assert.ok(!JSON.stringify(file(lib, of("blanks"))).includes('"fill"'));
  for (const fill of ["mix", "cyclers"]) {
    const x = of(fill), f = file(lib, x), names = Object.keys(f.filled); assert.equal(f.fill, fill); assert.equal(JSON.stringify(f), JSON.stringify(file(lib, d, fill)));
    // every one of them and the name that nobody knows, none of the others, never the commander
    assert.deepEqual(Object.values(f.filled).sort(), [...lost, "Xqzzt the Unprinted"].sort()); assert.equal(f.commander, d.commander); assert.equal(Object.values(f.cards).reduce((a, b) => a + b, 0), 99);
    for (const n of names) { assert.equal(standsIn(n)?.of, f.filled[n]); assert.ok(f.with.oracle[n] && f.with.cards[n].blank && f.with.cards[n].note.includes(f.filled[n]), n); assert.ok(!(f.filled[n] in f.cards) && !(f.filled[n] in f.with.cards)); }
    // (black is asked for less than green by these spells and has more lands)
    assert.equal(names.includes("Cycler (for Ghost Town)"), fill === "cyclers"); assert.equal(names.includes("Forest (for Ghost Town)"), fill === "mix"); assert.ok(names.includes("Cycler (for Xqzzt the Unprinted)"));
  }
  // no real card looks like a stand-in
  for (const l of [lib.works, lib.parts, lib.blanks]) for (const n in l) assert.equal(standsIn(n), null, n);
  // nothing missing: no choice, and the same deck whatever is asked for. A commander alone is nothing that could be filled
  const whole = `Commander\n1 ${SAI.commander}\n\nDeck\n99 Island`; for (const fill of FILLS) { const x = build(lib, whole, { fill }); assert.deepEqual([x.fill, missing(x).n, fillers(lib, x).length, slug(x)], [FILL, 0, 0, slug(build(lib, whole))]); }
  { const x = build(lib, "Commander\n1 Thelon of Havenwood\n\nDeck\n99 Forest", { fill: "blanks" }); assert.deepEqual([x.fill, missing(x).n, missing(x).rest, fillers(lib, x).length], [FILL, 1, 0, 0]); }
  // a deck without colours gets Wastes; no more than 100 cards for the names that nobody knows
  const w = build(lib, "Commander\n1 Kozilek, Butcher of Truth\n\nDeck\n1 Ghost Town\n5 Xqzzt the Unprinted\n96 Wastes"); assert.deepEqual(fillers(lib, w).map((s) => [s.name, s.n]), [["Wastes (for Ghost Town)", 1], ["Cycler (for Xqzzt the Unprinted)", 2]]); assert.match(says(w), /up to 100 cards/);
});
test("the choice makes another deck, a deck without the field has the default, and unknown names are kept", () => {
  const text = "Commander\n1 Thelon of Havenwood\n\nDeck\n1 Ghost Town\n2 Xqzzt the Unprinted, Unread\n1 Some Name (C21) 5\n40 Forest\n54 Swamp", d = build(lib, text), names = FILLS.map((fill) => slug(build(lib, text, { fill }))); assert.equal(new Set(names).size, 3); assert.equal(slug(d), names[0]);
  for (const fill of FILLS) { const x = build(lib, text, { fill }), y = build(lib, listed(x), { fill }); assert.equal(slug(y), slug(x)); assert.deepEqual(y.lost, x.lost); assert.equal(JSON.stringify(file(lib, y)), JSON.stringify(file(lib, x))); }
  // as it was kept before there was a choice
  const old = { name: "x", commander: "Thelon of Havenwood", partner: null, cards: { "Ghost Town": 1, Forest: 98 } }; assert.equal(slug(old), slug({ ...old, fill: "mix" })); assert.notEqual(slug(old), slug({ ...old, fill: "blanks" }));
  assert.equal(slug({ commander: "Sai, Master Thopterist", cards: { Island: 99 } }), "my2ghuziafmvy");
});
test("a commander that doesn't work, or too many cards: no win rate; else how far it may be off", () => {
  const dead = Object.keys(lib.blanks).filter((n) => !lib.blanks[n][4] && !/Land/.test(lib.blanks[n][1]) && !lib.blanks[n][5]?.c), lead = Object.keys(lib.blanks).find((n) => lib.card(n).about.c && !lib.card(n).about.p);
  const d = (c, k, fill) => build(lib, `Commander\n1 ${c}\n\nDeck\n${dead.slice(0, k).map((n) => `1 ${n}`).join("\n")}\n${99 - k} Wastes`, { fill }), of = (...x) => { const y = d(...x); assert.equal(y.size, 100); return misleads(y); };
  assert.deepEqual(MOST, { mix: 15, cyclers: 15, blanks: 10 });
  for (const fill of FILLS) { const m = MOST[fill]; for (const k of [0, 1, m]) assert.equal(of(SAI.commander, k, fill), "", `${k} ${fill}`); assert.equal(of(SAI.commander, m + 1, fill), `${m + 1} of its 100 cards don’t work here yet${fill === "blanks" ? ", too many to leave them blank" : ""}`); assert.equal(margin(d(SAI.commander, m + 1, fill)).measured, false); }
  assert.equal(of(lead, 0), `its commander (${lead}) doesn’t work here yet`); assert.equal(of(lead, 1), `its commander (${lead}) doesn’t work here yet, and neither does 1 other card`); assert.equal(of(lead, 12), `its commander (${lead}) doesn’t work here yet, and neither do 12 other cards`);
  // partners; the words are the same for a deck of the page, where the blanks have another name, and a deck without any is never meant
  const two = { commander: "A", partner: "B", size: 100 }; assert.equal(misleads({ ...two, hollow: ["B"], blanks: { n: 1 } }), "one of its commanders (B) doesn’t work here yet"); assert.equal(misleads({ ...two, hollow: ["A", "B"], blanks: { n: 5 } }), "its commanders (A and B) don’t work here yet, and neither do 3 other cards");
  const x = d(SAI.commander, 16); assert.equal(misleads({ size: x.size, hollow: x.hollow, blanks: x.blank, fill: x.fill }), misleads(x)); assert.equal(misleads(SAI), "");
  // 1.5 points times the root of their number; blanks also a third of a point a card too low
  const m = margin(d(SAI.commander, 9)), b = margin(d(SAI.commander, 9, "blanks")); assert.deepEqual([m.points, m.low, b.points, b.low], [4.5, 0, 4.5, 3]); assert.deepEqual([margin(SAI).points, doubt(SAI, 2), drift(SAI), remark(SAI, "Sai")], [0, "", "", ""]);
  assert.equal(doubt(d(SAI.commander, 9), 1.94), "±1.9 for chance, ±4.5 for 9 stand-ins"); assert.equal(doubt(d(SAI.commander, 9, "blanks"), 1.94), "±1.9 for chance, ±4.5 for 9 blanks; about 3 points too low"); assert.equal(doubt(d(SAI.commander, 1), 2), "±2.0 for chance, ±1.5 for 1 stand-in"); assert.match(doubt(d(lead, 3), 2), /isn’t known$/);
  const paged = (x) => ({ ...x, deal: file(lib, x).cards });
  assert.equal(remark(paged(d(SAI.commander, 9)), "Sai"), "9 of Sai’s 100 cards don’t work here yet; cyclers take their place. That can put its win rate off by about 5 points, on top of chance.");
  assert.equal(remark(d(SAI.commander, 9, "blanks"), "Sai"), "9 of Sai’s 100 cards don’t work here yet and stay blank. That makes its win rate about 3 points too low, give or take 5."); assert.equal(remark(d(lead, 0), "X"), "1 of X’s 100 cards, its commander, doesn’t work here yet. The deck is likely better than its result.");
  assert.equal(of(SAI.commander, 16, "blanks"), "16 of its 100 cards don’t work here yet"); assert.equal(remark(d(SAI.commander, 9, "blanks"), "Sai", false), "9 of Sai’s 100 cards don’t work here yet and stay blank.");
  // what takes the place is what the deck really has
  const land = (k, more = "", c = SAI.commander, fill) => remark(paged(build(lib, `Commander\n1 ${c}\n\nDeck\n${k} Ghost Town\n${more}\n${more ? 98 - k : 99 - k} Wastes`, { fill })), "X");
  assert.match(land(1), /^1 of X’s 100 cards doesn’t work here yet; a basic land takes its place\. That can/); assert.match(land(2), /yet; basic lands take their place\./); assert.match(land(1, `1 ${dead[0]}`), /^2 of .* don’t work here yet; basic lands and cyclers take their place\./);
  assert.match(land(1, "", lead), /^2 of X’s 100 cards, its commander among them, don’t work here yet; a basic land takes the place of the other\./); assert.match(land(1, "", lead, "blanks"), /among them, don’t work here yet and stay blank\./); assert.match(remark(d(SAI.commander, 1, "blanks"), "X"), /^1 of X’s 100 cards doesn’t work here yet and stays blank\./);
  assert.equal(drift(d(SAI.commander, 9, "blanks"), "The blanks"), "The blanks make its win rate about 3 points too low, give or take 5."); assert.match(drift(d(SAI.commander, 9), "The missing cards"), /^The missing cards can put its win rate off by about 5 points/);
  // names that nobody knows are missing cards too
  const u = build(lib, `Commander\n1 ${SAI.commander}\n\nDeck\n${Array.from({ length: 16 }, (_, i) => `1 Unbekannt ${"abcdefghijklmnop"[i]}`).join("\n")}\n83 Island`); assert.equal(misleads(u), "16 of its 100 cards don’t work here yet");
});
test("cards that work but for a line: told apart, a third of a missing card each, and no commander unless it was read", () => {
  const plain = Object.keys(lib.parts).filter((n) => !lib.parts[n][4] && !lib.parts[n][5]?.c), blank = Object.keys(lib.blanks).filter((n) => !lib.blanks[n][4] && !/Land/.test(lib.blanks[n][1]) && !lib.blanks[n][5]?.c), white = Object.keys(lib.parts).filter((n) => !lib.parts[n][5]?.c && !/Land/.test(lib.parts[n][1]));
  const d = (k, b = 0, fill, c = "Sai, Master Thopterist") => build(lib, `Commander\n1 ${c}\n\nDeck\n${[...white.slice(0, k), ...blank.slice(0, b)].map((n) => `1 ${n}`).join("\n")}\n${99 - k - b} Wastes`, { fill });
  assert.ok(plain.length > 20 && plain.includes("Vectis Gloves"));
  const c = lib.card("Vectis Gloves"); assert.deepEqual([c.state, c.missing, c.able], ["part", ["Artifact landwalk"], false]); assert.deepEqual([lib.card("Sol Ring").missing, lib.card("Sol Ring").able], [[], true]);
  const x = d(4, 3); assert.deepEqual([x.part.n, x.blank.n, x.exact.n + x.near.n, x.size], [4, 3, 93, 100]); assert.deepEqual(x.part.cards.map((y) => y.missing.length > 0), [true, true, true, true]); assert.deepEqual(missing(x), { n: 3, lead: 0, rest: 3, of: 100, part: 4, much: 3 + 4 * PART });
  // they play: nothing stands in for them, and the words go along
  const f = file(lib, x); assert.equal(Object.keys(f.filled).length, 3); for (const n of white.slice(0, 4)) { assert.equal(f.cards[n], 1); assert.ok(f.with.cards[n].missing.length && !f.with.cards[n].blank && f.with.oracle[n]); }
  // the win rate: they count for a part of a missing card, in the limit and in the margin
  const most = Math.floor(MOST.mix / PART); assert.equal(misleads(d(most)), ""); assert.equal(misleads(d(most + 1)), `${most + 1} of its 100 cards lack a line`); assert.match(misleads(d(3, 15)), /^15 of its 100 cards don’t work here yet and 3 more lack a line$/); assert.equal(misleads(d(0, 15)), "");
  assert.match(misleads(d(3, 10, "blanks")), /and 3 more lack a line, too many to leave them blank$/); assert.equal(margin(d(4)).points, 1.5 * Math.sqrt(4 * PART)); assert.equal(margin(d(4, 0, "blanks")).low, 0);
  assert.match(doubt(d(1), 2), /^±2\.0 for chance, ±\d\.\d for 1 card without a line$/); assert.match(doubt(d(4, 3), 2), /for 3 stand-ins and 4 cards without a line$/); assert.match(remark(d(1), "X"), /^1 of X’s 100 cards works but for a line\. That can put/); assert.match(remark({ ...x, deal: f.cards }, "X"), /^3 of X’s 100 cards don’t work here yet; cyclers take their place\. 4 more work but for a line\. That can/);
  // only partial cards: nothing to choose a stand-in for
  assert.equal(fillers(lib, d(4)).length, 0); assert.equal(slug(d(4)), slug(d(4, 0, "blanks")));
  // a commander that lacks a line doesn't count as working, one that was read does
  const lead = Object.keys(lib.parts).find((n) => lib.parts[n][5]?.c && !lib.parts[n][5].p && !lib.able.has(n)), good = [...lib.able].find((n) => !lib.parts[n][5].p), a = d(0, 0, undefined, lead), b = d(0, 0, undefined, good);
  assert.deepEqual([a.hollow, a.halved], [[lead], [lead]]); assert.equal(misleads(a), `its commander (${lead}) lacks a line here`); assert.match(misleads(d(0, 2, undefined, lead)), /lacks a line here, and 2 other cards don’t work yet$/); assert.match(remark(a, "X"), /^1 of X’s 100 cards works but for a line, its commander\. The deck is likely better/);
  assert.deepEqual([b.hollow, b.halved, misleads(b), b.part.n], [[], [], "", 1]); assert.equal(file(lib, a).with.cards[lead].missing.length > 0, true);
});
test("the page's own decks have no partial card", () => { for (const f of fs.readdirSync(path.join(root, "data/decks"))) { const x = json(`data/decks/${f}`); for (const n of [x.commander, x.partner, ...Object.keys(x.cards)].filter(Boolean)) assert.ok(!lib.parts[n], n); } });
test("a list may name its bracket", () => { const b = (t) => build(lib, `Name = X\n${t}\n\nCommander\n1 ${SAI.commander}\n\nDeck\n99 Island`); assert.equal(b("Bracket = 4").bracket, 4); assert.equal(b("Bracket: 2").bracket, 2); assert.equal(b("").bracket, 0); assert.equal(b("Bracket = 9").bracket, 0); assert.equal(b("Name = Y\nBracket = 4").bracket, 4); });
test("asking for missing cards: their names, nothing else, and an address that GitHub takes", () => {
  const of = (deck, name = "My secret deck") => build(lib, `Name = ${name}\n\nCommander\n1 ${SAI.commander}\n\nDeck\n${deck}`), read = (u) => { const q = new URL(u); return [q.searchParams.get("title"), q.searchParams.get("body")]; };
  assert.equal(wish(of("99 Island")), "");
  const u = wish(of("1 Ghost Town\n1 Squandered Resources\n1 Sol Ring\n1 Xqzzt the Unprinted\n95 Island")), [t, b] = read(u);
  assert.ok(u.startsWith("https://github.com/JeppeHagedorn/edh-pod-sim/issues/new?title=")); assert.match(t, /^Cards wanted: (Squandered Resources, Ghost Town|Ghost Town, Squandered Resources)$/);
  assert.match(b, /^These cards don’t work yet:\n\n- (Ghost Town\n- Squandered Resources|Squandered Resources\n- Ghost Town)\n$/); assert.doesNotMatch(t + b, /secret|Sai|Sol Ring|Island|Xqzzt/);
  const gloves = read(wish(build(lib, "Commander\n1 Krenko, Mob Boss\n\nDeck\n1 Vectis Gloves\n98 Mountain"))); assert.deepEqual(gloves, ["Cards wanted: Vectis Gloves", "These work but for a line:\n\n- Vectis Gloves\n"]);
  // more of the longest names than an address holds: as many as fit, the others are counted
  const long = Object.keys(lib.blanks).sort((a, c) => c.length - a.length).slice(0, 180).map((name) => ({ name })), v = wish({ blank: { cards: long }, part: { cards: [] } }), [vt, vb] = read(v), k = vb.match(/^- /gm).length;
  assert.ok(v.length <= 6000 && v.length > 5800, `${v.length}`); assert.match(vt, / and 177 more$/); assert.equal(+vb.match(/^And (\d+) more\.$/m)[1] + k, 180);
});
const exe = ["target/release/podsim", "target/quick/podsim"].map((x) => path.join(root, x)).find((x) => fs.existsSync(x));
if (exe) test("an added deck plays, and the others' games stay the same with it loaded", () => {
  const d = build(lib, "Commander\n1 Thelon of Havenwood\n\nDeck\n1 Chatterfang, Squirrel General\n1 Academy Manufactor\n1 Explore\n1 Massacre Wurm\n1 Kessig Cagebreakers\n1 Raging Ravine\n1 Ghost Town\n40 Forest\n52 Swamp"), t = JSON.stringify(file(lib, d, "blanks"));
  const ask = (...r) => execFileSync(exe, ["json"], { input: r.map((x) => JSON.stringify(x)).join("\n") + "\n", maxBuffer: 1e9 }).toString().trim().split("\n").map((l) => { const o = JSON.parse(l); if (o.error) throw new Error(o.error); return o; });
  const mix = JSON.stringify(file(lib, d, "mix"));
  const maps = fs.readdirSync(path.join(root, "data/cards")).map((f) => [f, fs.readFileSync(path.join(root, "data/cards", f), "utf8")]), oracle = fs.readFileSync(path.join(root, "data/oracle.json"), "utf8"), decks = ["sai", "wort", "giada", "vren"].map((s) => [s, fs.readFileSync(path.join(root, `data/decks/${s}.json`), "utf8")]);
  const sim = { sim: { decks: decks.map((x) => x[0]), seed: 1, n: 12 } }, [, a] = ask({ init: { oracle, maps, decks } }, sim), [i, b, c] = ask({ init: { oracle, maps, decks: [...decks, ["mine", t]] } }, sim, { sim: { decks: ["mine", "sai", "wort", "giada"], seed: 1, n: 12 } });
  assert.deepEqual(a, b); assert.equal(c.games.length, 12);
  assert.deepEqual(i.cards.filter((x) => x[7]).map((x) => x[0]).sort(), Object.keys(d.cards).concat(d.commander).filter((n) => lib.card(n).state === "blank").sort());
  const [j, e, g] = ask({ init: { oracle, maps, decks: [...decks, ["mine", mix]] } }, sim, { sim: { decks: ["mine", "sai", "wort", "giada"], seed: 1, n: 12 } });
  assert.deepEqual(a, e); assert.equal(g.games.length, 12);
  assert.deepEqual(j.cards.filter((x) => x[7]).map((x) => x[0]).sort(), [...Object.keys(JSON.parse(mix).filled), ...[d.commander].filter((n) => lib.card(n).state === "blank")].sort());
});
console.log(`${n} tests of lists, names, commanders, brackets: all well${exe ? "" : " (no engine built: nothing played)"}`);
