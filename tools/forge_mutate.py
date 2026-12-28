#!/usr/bin/env python3
"""Does the converter read every word of a script? Takes each parameter out of each converted card, one at a time, and converts again: if the entry stays
the same, the parameter says nothing new (a default, a hint) or it was dropped in silence. The same for the fields of K: lines, and for whole lines.

  python3 tools/forge_mutate.py --forge DIR             all converted cards; pairs that aren't in the list of allowed ones are an error (about a minute)
  python3 tools/forge_mutate.py --forge DIR "Card" ...  these cards, with what has no effect on each
  python3 tools/forge_mutate.py --forge DIR --list      everything without effect, allowed or not, with how many cards and examples
  ... --part K/N        every N-th card, from the K-th on (0 to N - 1): for two processes

tools/forge_allowed.json holds what was read and found to be harmless: {"the parameter": "why"}. A key is "Api Param$ Value" (one value), "Api Param$"
(whatever its value: the card says it elsewhere, or it is about looks) or the same without the Api for all of them; "*" stands for the Api of K: lines.
Put a pair in there only after reading what Forge does with the parameter and what the card says.
"""
import argparse, collections, json, os, pathlib, re, sys, time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import from_forge as X   # noqa: E402

ALLOWED = pathlib.Path(__file__).with_name("forge_allowed.json")
# what a line does stands first in it: taking that out is no change of a parameter
HEADS = {"AB", "SP", "DB", "Mode", "Event"}


def entry(forge, name, script):
    """The converted card as text, or None. A mutant may break anything: that counts as noticed."""
    forge.new = {}
    try: e = forge.convert_text(name, script)
    except X.Refuse: return None
    except (TypeError, KeyError, ValueError, AttributeError, IndexError, RecursionError): return None
    return json.dumps([e[0], forge.new], sort_keys=True)


def looks(k):
    """Words for the reader and hints for Forge's pilot."""
    return k in X.SAYS or "Desc" in k or k.startswith("AI") or k.endswith("AILogic") or k == "TgtPrompt"


def mutants(script):
    """(what was taken out, the script without it)"""
    L = script.split("\n"); used = lambda n, i: any(re.search(rf"\b{re.escape(n)}\b", l) for j, l in enumerate(L) if j != i and not l.startswith("Oracle"))
    for i, l in enumerate(L):
        m = re.match(r"(A|T|S|R|SVar:([^:]*)):(.*)$", l)
        if m and "$" in m[3] and " | " in m[3] or m and re.match(r"(AB|SP|DB|Mode|Event)\$", m[3]):
            ps = m[3].split(" | "); head = re.match(r"(\w+)\$ *([\w,]*)", ps[0]); api = head[2] if head else "?"
            if m[2] is not None and not used(m[2], i): continue   # (nothing calls it)
            for j, p in enumerate(ps):
                k, _, v = p.partition("$"); k, v = k.strip(), v.strip()
                if j == 0 or k in HEADS or looks(k): continue
                yield (api, k, v), "\n".join(L[:i] + [f"{m[1]}:" + " | ".join(ps[:j] + ps[j + 1:])] + L[i + 1:])
        elif l.startswith("K:"):
            a = l[2:].split(":")
            for j in range(1, len(a)):
                # (a field in the middle leaves an empty place)
                yield (f"K:{a[0]}", f"field {j}", a[j]), "\n".join(L[:i] + ["K:" + ":".join(a[:j] + ([""] + a[j + 1:] if j + 1 < len(a) else []))] + L[i + 1:])
            yield ("K:", a[0], ""), "\n".join(L[:i] + L[i + 1:])
        if re.match(r"[ATSR]:", l): yield ("line", l.split(" | ")[0].split(":", 1)[0] + ":" + re.sub(r"\$ *", " ", l.split(" | ")[0].split(":", 1)[1]), ""), "\n".join(L[:i] + L[i + 1:])


def silent(forge, name):
    """What can be taken out of a card without any effect: [(api, param, value)], how many were tried; None if it isn't converted."""
    s = forge.script(name)
    if s is None: return None
    was = entry(forge, name, s)
    if was is None: return None
    out, n = [], 0
    for what, m in mutants(s):
        n += 1
        if entry(forge, name, m) == was: out.append(what)
    return out, n


def allowed(what, ok):
    """Why this is harmless, or None."""
    a, k, v = what
    return next((ok[x] for x in (f"{a} {k}$ {v}", f"{k}$ {v}", f"{a} {k}$", f"{k}$") if x in ok), None)


def cards(forge):
    """Every card that is converted by the library (not those by hand)."""
    hand = X.by_hand(); works = json.loads((X.ROOT / "data/library/works.json").read_text(encoding="utf-8"))["cards"]
    return [n for n, c in works.items() if c[6] not in (0,) and n not in hand and forge.script(n)]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cards", nargs="*"); ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--list", action="store_true"); ap.add_argument("--part", default="0/1")
    a = ap.parse_args(); forge = X.Forge(a.forge or "."); ok = json.loads(ALLOWED.read_text(encoding="utf-8")) if ALLOWED.exists() else {}
    k, n = map(int, a.part.split("/")); t = time.time(); tried = done = 0; found = collections.defaultdict(list)
    for c in a.cards or cards(forge)[k::n]:
        r = silent(forge, c)
        if r is None:
            if a.cards: print(f"{c}: not converted")
            continue
        done += 1; tried += r[1]
        for w in r[0]: found[w].append(c)
        if a.cards: print(c, *(f"\n   {w[0]} {w[1]}$ {w[2]}   {allowed(w, ok) or 'NOT ALLOWED'}" for w in r[0]))
    bad = {w: l for w, l in found.items() if allowed(w, ok) is None}
    if not a.cards:
        for w, l in sorted((found if a.list else bad).items(), key=lambda x: (-len(x[1]), x[0])): print(f"{len(l):5}  {w[0]} {w[1]}$ {w[2][:90]}   ({'; '.join(l[:3])}){'' if w in bad else '   ok'}")
    print(f"{done} cards, {tried} changes, {sum(map(len, found.values()))} without effect, {sum(map(len, bad.values()))} of them not allowed ({len(bad)} kinds), {time.time() - t:.0f} s")
    return bool(bad)


if __name__ == "__main__": sys.exit(main())
