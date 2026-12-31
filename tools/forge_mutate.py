#!/usr/bin/env python3
"""Does the converter read every word of a script? Changes one thing at a time in each converted card and converts again: takes out a parameter, a field of a K:
line or a whole line; takes one word out of a value ("+Other", ".nonToken", one of several kinds, "/Twice"); makes a number one greater; puts another word in its
place (your - an opponent's, at least - more than, exile - hand, rounded up - down, +1/+1 - -1/-1). If the entry stays the same, that part says nothing new
(a default, a hint) or it was dropped in silence.

  python3 tools/forge_mutate.py --forge DIR             all cards that the converter takes now; whatever isn't in the list of allowed ones is an error (two or three minutes)
  python3 tools/forge_mutate.py --forge DIR --new [C]   only the cards that are new, or have another entry, since commit C (HEAD): after each new part
  python3 tools/forge_mutate.py --forge DIR "Card" ...  these cards, with what has no effect on each
  python3 tools/forge_mutate.py --forge DIR --list      everything without effect, allowed or not, with how many cards and examples
  python3 tools/forge_mutate.py --forge DIR --accept KIND ... --why "..."   puts these kinds (as they are printed) on the list, for the cards that have them now; --all: for every card
  ... --jobs N          processes (2)

tools/forge_allowed.json holds what was read and found to be harmless: {"the change": "why"}, or {"the change": ["why", card, ...]} where it is harmless on these
cards only (above all "you may": whether it can be declined has to be looked at for each). A key is "Api Param$ Value" (one value), "Api Param$" (whatever its
value: the card says it elsewhere, or it is about looks) or the same without the Api for all of them; "*" stands for the Api of K: lines. A change inside a value
is written "~-Other" (taken out), "~GE>GT" (replaced), "~+1" (a number).
Put a pair in there only after reading what Forge does with it and what the card says. A changed script goes through the same class of converters as the card.
"""
import argparse, collections, json, multiprocessing, os, pathlib, re, sys, time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import from_forge as X   # noqa: E402
import forge_cards       # noqa: E402

ALLOWED = pathlib.Path(__file__).with_name("forge_allowed.json")
# what a line does stands first in it: taking that out is no change of a parameter
HEADS = {"AB", "SP", "DB", "Mode", "Event"}


def entry(forge, name, script, cls=None):
    """The converted card as text, or None. A mutant may break anything: that counts as noticed. `cls`: only this class of converters."""
    forge.new = {}; forge.cls = cls
    try: e = forge.convert_text(name, script)
    except X.Refuse: return None
    except (TypeError, KeyError, ValueError, AttributeError, IndexError, RecursionError, OSError): return None
    finally: forge.cls = None
    return json.dumps([e[0], forge.new], sort_keys=True)


# one word in place of another: a converter that takes both for the same thing hasn't read it
SWAPS = [(re.compile(a), b) for a, b in ((r"\bYouCtrl\b", "OppCtrl"), (r"\bOppCtrl\b", "YouCtrl"), (r"\bYouDontCtrl\b", "YouCtrl"), (r"\bYouOwn\b", "OppOwn"), (r"\bOppOwn\b", "YouOwn"), (r"^You$", "Opponent"), (r"^(Player\.)?Opponent$", "You"), (r"^Player$", "Opponent"),
         (r"GE(?=\w)", "GT"), (r"LE(?=[\dXYZ])", "LT"), (r"EQ(?=\w)", "GE"), (r"^GE$", "GT"), (r"^LE$", "LT"), (r"\bHalfUp\b", "HalfDown"), (r"\bHalfDown\b", "HalfUp"), (r"\bP1P1\b", "M1M1"), (r"\bM1M1\b", "P1P1"), (r"^Exile$", "Hand"), (r"^Hand$", "Graveyard"), (r"^Graveyard$", "Exile"),
         (r"^Battlefield$", "Graveyard"), (r"^Library$", "Hand"), (r"^End of Turn$", "Upkeep"), (r"^Upkeep$", "End of Turn"), (r"\bCardPower\b", "CardToughness"), (r"\bCardToughness\b", "CardPower"), (r"^Targeted$", "Self"), (r"ValidGraveyard\b", "ValidHand"), (r"ValidHand\b", "ValidGraveyard"),
         (r"^Untap$", "Upkeep"), (r"^Attacks$", "Blocks"), (r"^Blocks$", "Attacks"), (r"^Main1$", "Upkeep"))]


def inside(v):
    """The changes within a value: (what, the new value). The words that Forge shows for a cost stay as they are."""
    said = [m.span() for m in re.finditer(r"/[^/<>]*(?=>)", v) if v[: m.start()].count("<") and "<" in v and v[v.rindex("<", 0, m.start()): m.start()].count("/") > 0]
    free = lambda i: not any(a <= i < b for a, b in said)
    for m in re.finditer(r"([.+])(!?[A-Za-z][^.+,&|/<>;$]*)", v):
        if not free(m.start()) or re.search(r"/(Times|Plus|Minus|NMinus|LimitMax)$", v[: m.start()]) or re.match(r"[.+]\w+[.]\d", v[m.start():]): continue
        rest = v[m.end():]
        yield "-" + m[2].strip(), v[: m.start()] + ("." + rest[1:] if m[1] == "." and rest[:1] == "+" else rest)
    for sep in (",", " & ", ";"):
        if sep in v and "<" not in v:
            a = v.split(sep)
            for i in range(len(a)): yield "-" + sep.strip() + a[i], sep.join(a[:i] + a[i + 1:])
    for m in re.finditer(r"/(Twice|Thrice|HalfUp|HalfDown|(Times|Plus|Minus|NMinus|LimitMax)\.\w+)", v): yield "-" + m[0], v[: m.start()] + v[m.end():]
    for m in re.finditer(r"(?<![\w])[-+]?\d+|(?<=[EQT_.])\d+", v):
        # (one of itself can't be two)
        if free(m.start()) and not re.match(r"1/(CARDNAME|NICKNAME|OriginalHost)\b", v[m.start():]): yield "+1", v[: m.start()] + ("+" if m[0][0] == "+" else "") + str(int(m[0]) + 1) + v[m.end():]
    for w, to in SWAPS:
        for m in w.finditer(v):
            if free(m.start()): yield f"{m[0]}>{to}", v[: m.start()] + to + v[m.end():]


def looks(k):
    """Words for the reader and hints for Forge's pilot."""
    return k in X.SAYS or "Desc" in k or k.startswith("AI") or k.endswith("AILogic") or k == "TgtPrompt"


def mutants(script):
    """(what was taken out, the script without it)"""
    L = script.split("\n"); B = [re.sub(r"\bAI\w*\$[^|]*", "", l) if not re.match("Oracle|SVar:(AI|NeedsToPlay|BuffedBy|AntiBuff|NonStacking|PlayMain)", l) else "" for l in L]; used = lambda n, i: any(re.search(rf"\b{re.escape(n)}\b", l) for j, l in enumerate(B) if j != i)
    for i, l in enumerate(L):
        m = re.match(r"(A|T|S|R|SVar:([^:]*)):(.*)$", l)
        if m and "$" in m[3] and " | " in m[3] or m and re.match(r"(AB|SP|DB|Mode|Event)\$", m[3]):
            ps = m[3].split(" | "); head = re.match(r"(\w+)\$ *([\w,]*)", ps[0]); api = head[2] if head else "?"
            if m[2] is not None and not used(m[2], i): continue   # (nothing calls it)
            for j, p in enumerate(ps):
                k, _, v = p.partition("$"); k, v = k.strip(), v.strip()
                if j == 0 or k in HEADS or looks(k): continue
                yield (api, k, v), "\n".join(L[:i] + [f"{m[1]}:" + " | ".join(ps[:j] + ps[j + 1:])] + L[i + 1:])
                for w, x in inside(v): yield (api, k, "~" + w), "\n".join(L[:i] + [f"{m[1]}:" + " | ".join(ps[:j] + [f"{k}$ {x}"] + ps[j + 1:])] + L[i + 1:])
        elif m and m[2] is not None and "$" in m[3] and used(m[2], i):
            # (a number: "SVar:X:Count$Valid Creature.YouCtrl/Twice")
            for w, x in inside(m[3]): yield ("SVar", re.split(r"[ $.]", m[3].split("$", 1)[1])[0] if m[3].startswith("Count$") else m[3].split("$")[0], "~" + w), "\n".join(L[:i] + [f"{m[1]}:{x}"] + L[i + 1:])
        elif l.startswith("K:"):
            a = l[2:].split(":")
            for j in range(1, len(a)):
                # (a field in the middle leaves an empty place)
                yield (f"K:{a[0]}", f"field {j}", a[j]), "\n".join(L[:i] + ["K:" + ":".join(a[:j] + ([""] + a[j + 1:] if j + 1 < len(a) else []))] + L[i + 1:])
                for w, x in inside(a[j]): yield (f"K:{a[0]}", f"field {j}", "~" + w), "\n".join(L[:i] + ["K:" + ":".join([*a[:j], x, *a[j + 1:]])] + L[i + 1:])
            yield ("K:", a[0], ""), "\n".join(L[:i] + L[i + 1:])
        if re.match(r"[ATSR]:", l): yield ("line", l.split(" | ")[0].split(":", 1)[0] + ":" + re.sub(r"\$ *", " ", l.split(" | ")[0].split(":", 1)[1]), ""), "\n".join(L[:i] + L[i + 1:])


def silent(forge, name, ok=None):
    """What can be changed in a card without any effect: [(api, param, value)], how many were tried; None if it isn't converted. `ok`: leaves out what is allowed anyway."""
    s = forge.script(name)
    if s is None: return None
    cls = X.Converter
    if (was := entry(forge, name, s, cls)) is None:
        # --- late
        for cls in (X.General, X.Latest):
            if (was := entry(forge, name, s, cls)) is not None: break
        else: return None
    out, n = [], 0
    for what, m in mutants(s):
        n += 1
        if ok is not None and allowed(what, ok, name): continue
        if what not in out and entry(forge, name, m, cls) == was: out.append(what)
    return out, n


def keys(what):
    a, k, v = what
    return f"{a} {k}$ {v}", f"{k}$ {v}", f"{a} {k}$", f"{k}$"


def allowed(what, ok, name=None):
    """Why this is harmless, or None."""
    # (a parameter that means nothing whatever its value may change within, too)
    return next((ok[x] if isinstance(ok[x], str) else ok[x][0] for x in keys(what) if x in ok and (isinstance(ok[x], str) or name in ok[x][1:])), None)


FORGE = None


def work(x):
    global FORGE
    root, names, ok = x; FORGE = FORGE or forge_cards.open_(root)
    return [(c, silent(FORGE, c, ok)) for c in names]


def write(ok): ALLOWED.write_text("{\n" + ",\n".join(" " + json.dumps(k, ensure_ascii=False) + ": " + json.dumps(ok[k], ensure_ascii=False) for k in sorted(ok)) + "\n}\n", encoding="utf-8")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cards", nargs="*"); ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--list", action="store_true"); ap.add_argument("--jobs", type=int, default=2); ap.add_argument("--json")
    ap.add_argument("--accept", nargs="+"); ap.add_argument("--why"); ap.add_argument("--all", action="store_true"); forge_cards.options(ap)
    a = ap.parse_args(); forge = forge_cards.half(a); ok = json.loads(ALLOWED.read_text(encoding="utf-8")) if ALLOWED.exists() else {}
    t = time.time(); tried = done = 0; found = collections.defaultdict(list); told = {}
    names = a.cards or (forge_cards.parts() if a.partial else forge_cards.cards(forge, a.new)); some = [names[k:k + 200] for k in range(0, len(names), 200)]; skip = None if a.list or a.cards else ok
    jobs = [(a.forge or ".", x, skip) for x in some]
    with multiprocessing.Pool(a.jobs) if len(jobs) > 1 and a.jobs > 1 else multiprocessing.Pool(1) as pool:
        for r in pool.imap(work, jobs):
            for c, x in r:
                if x is None:
                    if a.cards: print(f"{c}: not converted")
                    continue
                done += 1; tried += x[1]
                for w in x[0]: found[w].append(c)
                if a.cards: print(c, *(f"\n   {w[0]} {w[1]}$ {w[2]}   {allowed(w, ok, c) or 'NOT ALLOWED'}" for w in x[0]))
    bad = {w: b for w, l in found.items() if (b := [c for c in l if allowed(w, ok, c) is None])}
    if a.accept:
        if not a.why: ap.error("--why: what makes it harmless")
        for k in a.accept:
            l = sorted({c for w, b in bad.items() if k in keys(w) for c in b}); had = ok.get(k)
            if a.all: ok[k] = a.why
            elif l: ok[k] = [a.why, *sorted(set(l) | set(had[1:] if isinstance(had, list) else ()))]
            print(f"{k}: {len(l)} cards")
        write(ok); return 0
    if a.json: pathlib.Path(a.json).write_text(json.dumps([[*w, l] for w, l in bad.items()], ensure_ascii=False), encoding="utf-8")
    if not a.cards:
        for w, l in sorted((found if a.list else bad).items(), key=lambda x: (-len(x[1]), x[0])): print(f"{len(l):5}  {w[0]} {w[1]}$ {w[2][:90]}   ({'; '.join(l[:3])}){'' if w in bad else '   ok'}")
    print(f"{done} cards, {tried} changes, {sum(map(len, found.values()))} without effect{'' if skip is None else ' that is not allowed'}, {sum(map(len, bad.values()))} of them not allowed ({len(bad)} kinds), {time.time() - t:.0f} s")
    return bool(bad)


if __name__ == "__main__": sys.exit(main())
