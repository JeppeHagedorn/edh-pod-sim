#!/usr/bin/env python3
"""Builds the web page into site/: the engine as WebAssembly, the card data and web/.
python3 tools/build_site.py && python3 -m http.server -d site
"""
import hashlib, json, pathlib, shutil, subprocess
from brackets import conflict, refused, rules
from shown import shown
ROOT = pathlib.Path(__file__).resolve().parent.parent
subprocess.run(["cargo", "build", "--release", "--lib", "--target", "wasm32-unknown-unknown", "--config", "profile.release.debug=0", "--config", 'profile.release.strip="symbols"',   # (the names of functions were an eighth of the file)
    # (deep chains of triggers: 1 MB, the default, was too little in a game of Hapatra, Sephiroth, Wort and Kastral; the command line has `STACK`)
    "--config", 'target.wasm32-unknown-unknown.rustflags=["-Clink-arg=-zstack-size=16777216"]'], cwd=ROOT, check=True)
out = ROOT / "site"
shutil.rmtree(out, ignore_errors=True)
shutil.copytree(ROOT / "web", out)
shutil.copy(ROOT / "target/wasm32-unknown-unknown/release/podsim.wasm", out / "engine.wasm")
data = lambda d: [[p.stem, p.read_text()] for p in sorted((ROOT / "data" / d).glob("*.json"))]
decks = [[s, (ROOT / f"data/decks/{s}.json").read_text()] for s in shown(ROOT)]
images = json.loads((ROOT / "data/images.json").read_text())
missing = {n for _, t in decks for d in [json.loads(t)] for n in [*d["cards"], d["commander"], d.get("partner")] if n} - set(images)
if missing: raise SystemExit(f"no image for {sorted(missing)}: run tools/images.py")
for s, t in decks:
    d, floor = json.loads(t), rules(s)["floor"]
    if refused(s, d, floor): raise SystemExit(f"{s}: {refused(s, d, floor)} (tools/brackets.py {s})")
    if conflict(s, floor): print(f"{s}: {conflict(s, floor)}; the owner's word stands")
    if d.get("kind") not in ("precon", "playgroup"): raise SystemExit(f'{s}: "kind" is "precon" or "playgroup"')
b = json.loads((ROOT / "data/brackets.json").read_text())
# the library of converted cards: loaded only when somebody adds a deck
(out / "library").mkdir()
lib = [(ROOT / f"data/library/{n}.json").read_bytes() for n in ("works", "blanks", "names", "combos")]
for n, t in zip(("works", "blanks", "names", "combos"), lib): (out / f"library/{n}.json").write_bytes(t)
brackets = dict(source=b["source"], brackets=[{k: x[k] for k in ("n", "name", "about")} for x in b["brackets"]], changers=[c.split(" // ")[0] for c in b["game_changers"]["cards"]],
                # what a deck that somebody adds is judged by (`demands` in web/deck.js)
                rules=dict(brackets=[{k: x[k] for k in ("n", "game_changers", "fast_mana", "two_card_combos", "extra_turns")} for x in b["brackets"]], game_changers=dict(cards=b["game_changers"]["cards"]),
                           combos=dict(decks={s: [{k: c[k] for k in ("cards", "intended", "needs") if k in c} for c in l] for s, l in b["combos"]["decks"].items()})))
# lists that the page offers for a start: data/lists, in the order of their file names
lists = [dict(name=t.split("\n", 1)[0].split("=", 1)[1].strip(), text=t.strip() + "\n") for p in sorted((ROOT / "data/lists").glob("*.txt")) for t in [p.read_text(encoding="utf-8")]]
shutil.copy(ROOT / "LICENSE", out / "LICENSE")
(out / "site.json").write_text(json.dumps(dict(lists=lists, oracle=(ROOT / "data/oracle.json").read_text(), maps=data("cards"), decks=decks, images=images, library=hashlib.sha256(b"".join(lib)).hexdigest()[:12], brackets=brackets, synergy={k: json.loads(t) for k, t in data("synergy") if k in shown(ROOT)})))
version = hashlib.sha256(b"".join(p.read_bytes() for p in sorted(out.rglob("*")) if p.is_file())).hexdigest()[:12]
page = (out / "index.html").read_text()
for f in ("app.js", "style.css"): assert f'"{f}"' in page; page = page.replace(f'"{f}"', f'"{f}?v={version}"')
(out / "index.html").write_text(page)
(out / "version.txt").write_text(version)
print({p.name: f"{p.stat().st_size // 1024} KB" for p in out.rglob("*") if p.is_file()})
