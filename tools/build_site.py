#!/usr/bin/env python3
"""Builds the web page into site/: the engine as WebAssembly, the card data and web/.
python3 tools/build_site.py && python3 -m http.server -d site
"""
import hashlib, json, pathlib, shutil, subprocess
from brackets import conflict, refused, rules
from shown import shown
ROOT = pathlib.Path(__file__).resolve().parent.parent
subprocess.run(["cargo", "build", "--release", "--lib", "--target", "wasm32-unknown-unknown", "--config", "profile.release.debug=0",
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
b = json.loads((ROOT / "data/brackets.json").read_text())
brackets = dict(source=b["source"], brackets=[{k: x[k] for k in ("n", "name", "about")} for x in b["brackets"]], changers=[c.split(" // ")[0] for c in b["game_changers"]["cards"]])
(out / "site.json").write_text(json.dumps(dict(oracle=(ROOT / "data/oracle.json").read_text(), maps=data("cards"), decks=decks, images=images, brackets=brackets, synergy={k: json.loads(t) for k, t in data("synergy") if k in shown(ROOT)})))
version = hashlib.sha256(b"".join(p.read_bytes() for p in sorted(out.iterdir()))).hexdigest()[:12]
page = (out / "index.html").read_text()
for f in ("app.js", "style.css"): assert f'"{f}"' in page; page = page.replace(f'"{f}"', f'"{f}?v={version}"')
(out / "index.html").write_text(page)
(out / "version.txt").write_text(version)
print({p.name: f"{p.stat().st_size // 1024} KB" for p in out.iterdir()})
