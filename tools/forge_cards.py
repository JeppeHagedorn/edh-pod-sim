"""Which cards the checks look at: what the converter takes now, or only what it didn't take, or took otherwise, in the library of a commit (`--new COMMIT`)."""
import hashlib, json, pathlib, random, re, subprocess, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import from_forge as X   # noqa: E402

NO_CARDS = {"Plane", "Phenomenon", "Scheme", "Vanguard", "Conspiracy", "Dungeon", "Emblem", "Ongoing"}


def refused():
    """{card: why} of tools/refuse.json."""
    return json.loads((X.ROOT / "tools/refuse.json").read_text(encoding="utf-8"))


def print_of(*x):
    """A short fingerprint: what has been settled about a card holds as long as this stays the same. (`foe` is what a pilot waits for and `prize` what it is worth to it, no rules of the card.)"""
    return hashlib.sha1("\0".join(re.sub(r' foe\b|, "prize": [\d.]+|"prize": [\d.]+, ', "", json.dumps(y, sort_keys=True, ensure_ascii=False)) for y in x).encode()).hexdigest()[:8]


def names(forge):
    """The first name of every script that is a card."""
    out = {}
    for p in sorted(forge.cards.rglob("*.txt")):
        if "rebalanced" in p.parts: continue
        s = p.read_text(encoding="utf-8"); n, t = re.search(r"^Name:(.*)$", s, re.M), re.search(r"^Types:(.*)$", s, re.M)
        if n and t and not NO_CARDS & set(t[1].split()): out.setdefault(n[1].strip(), s)
    return out


def library(commit=None):
    """The library as it is here, or as it was in a commit."""
    if commit is None: return json.loads((X.ROOT / "data/library/works.json").read_text(encoding="utf-8"))
    r = subprocess.run(["git", "-C", str(X.ROOT), "show", f"{commit}:data/library/works.json"], capture_output=True, text=True)
    if r.returncode: sys.exit(r.stderr)
    return json.loads(r.stdout)


def converted(forge, seed=None):
    """{card: (entry, facts)} of all that the converter takes now, whatever the library says. Not those made by hand and those of tools/refuse.json. A quarter of a minute. `seed`: in another order."""
    hand, no, out = X.by_hand(), refused(), {}
    every = list(names(forge).items())
    if seed is not None: random.Random(seed).shuffle(every)
    for n, s in every:
        if n in hand or n in no: continue
        try: out[n] = forge.convert(n) if forge.script(n) == s else forge.convert_text(n, s)
        except X.Refuse: pass
    return out


def cards(forge, new=None):
    """The names of all converted cards, or of those that are new or changed since a commit."""
    now = converted(forge)
    if new is None: return list(now)
    lib = library(new); had, tokens = lib["cards"], lib["tokens"]
    def told(e, t):
        """An entry with what its tokens are."""
        out, seen = [e], set()
        def walk(x):
            if isinstance(x, dict): [walk(v) for v in x.values()]
            elif isinstance(x, list): [walk(v) for v in x]
            elif isinstance(x, str) and x in t and x not in seen: seen.add(x); out.append([x, t[x]]); walk(t[x])
        walk(e); return json.dumps(out, sort_keys=True)
    plain = lambda e: None if e == {} else e
    return [n for n, (e, o) in now.items() if n not in had or had[n][6] not in (0, None) and told(e, forge.new) != told(had[n][6], tokens) or had[n][6] is None and o["text"] and not o["type"].startswith("Basic ") and plain(e) is not None]


def open_(root):
    """The converter; "half:DIR": of the partial cards (tools/forge_partial.py) only what is left of them."""
    if not root.startswith("half:"): return X.Forge(root)
    from forge_partial import Half
    return Half(root[5:])


def half(a):
    """Reads --partial: the checks then look at the partial cards of the library, without the missing lines."""
    if not a.partial: return X.Forge(a.forge or ".")
    a.forge = "half:" + a.forge; return open_(a.forge)


def parts(): return list(json.loads((X.ROOT / "data/library/parts.json").read_text(encoding="utf-8"))["cards"])


def options(ap):
    ap.add_argument("--partial", action="store_true", help="the cards that work but for a line (data/library/parts.json), as if they were printed without it")
    ap.add_argument("--new", metavar="COMMIT", nargs="?", const="HEAD", help="only cards that are new or have another entry than in the library of this commit (HEAD)")
