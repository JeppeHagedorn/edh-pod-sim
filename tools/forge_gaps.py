#!/usr/bin/env python3
"""What should tools/from_forge.py (and the engine) learn next? Every missing part of every refused card, not only the first, and which parts open the most cards.

  python3 tools/forge_gaps.py --forge DIR                 greedy: the part (or pair of parts) that completes the most cards, again and again
  python3 tools/forge_gaps.py --forge DIR --show PART     the cards that miss a part whose name contains PART, with the line that fails
  python3 tools/forge_gaps.py --forge DIR --decks         precons with a working commander and few refusals; --deck NAME: what a deck still misses

A card counts by where it is played: 3 for each of Forge's Commander precons that has it, 9 for each as its commander, 10 and 30 in the four Bloomburrow ones, 1 for being a card.
"""
import argparse, collections, json, os, pathlib, re, statistics, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import from_forge   # noqa: E402
from from_forge import Converter, Forge, General, Latest, Num, P, Refuse, by_hand   # noqa: E402

GAPS = None


def key(x):
    """The name of a part: what kind of thing, and the words that say which."""
    w, p = x.what, x.part
    if w in ("number",):
        p = re.sub(r"(Valid\w*|LastStateBattlefield|LastStateBattlefieldWithFallback) [^$/]+", r"\1 F", p)
        return f"number {re.sub(r'[0-9]+', 'N', p)[:70]}"
    if w == "filter word": return "filter " + re.sub(r"\d+", "N", re.split(r"[ (]", p)[0])
    if w == "filter": return "filter form"
    if w.startswith("keyword") and w != "keyword": return w
    if w == "keyword": return "keyword " + re.sub(r"[:\d].*", "", p)
    if w in ("condition", "who", "what", "target", "token", "copy"): return f"{w} {re.sub(r'[0-9]+', 'N', p)[:50]}"
    if w.startswith("effect") or w in ("dig", "counters", "from Graveyard to Battlefield"):
        q = dict(re.findall(r"(\w+)\$ ([^|]*)", p))
        x = " ".join(f"{k}={q[k].strip()}" for k in ("StaticAbilities", "CounterType", "Duration", "Destination", "DestinationZone") if k in q and k != "StaticAbilities")
        return f"{w} {x}".strip()
    if w.startswith("static"):
        return w + " " + " ".join(sorted(k for k in re.findall(r"(\w+)\$", p) if k not in from_forge.SAYS and k not in ("Mode", "Affected", "EffectZone", "ValidCard")))[:60]
    return w if len(w) > 14 else f"{w} {re.sub(r'[0-9]+', 'N', p)[:40]}"


def soft(cls):
    """A converter that notes what it can't do and goes on."""
    def guard(name, dummy):
        old = getattr(cls, name)
        def f(self, *a, **k):
            try: return old(self, *a, **k)
            except Refuse as x:
                if getattr(self, "hard", 0): raise
                GAPS.append((key(x), f"{x}"[:300])); return dummy(self, *a)
            except (TypeError, KeyError, ValueError, AttributeError, IndexError) as x:
                if getattr(self, "hard", 0): raise
                GAPS.append(("unexpected form", repr(x))); return dummy(self, *a)
        return f
    d = {n: guard(n, lambda self, *a: None) for n in ("keyword", "ability", "trigger", "static", "replacement", "proofread", "enters_with", "feeds", "itself_too")}
    d |= {n: guard(n, lambda self, *a: "creature") for n in ("alt",)}
    d |= {n: guard(n, lambda self, *a: Num(2)) for n in ("count",)}
    d |= {n: guard(n, lambda self, *a: {}) for n in ("cost",)}
    d |= {n: guard(n, lambda self, *a: "creature_died") for n in ("conds",)}
    d |= {n: guard(n, lambda self, *a: "flying") for n in ("keywords",)}
    d |= {n: guard(n, lambda self, *a: [{"do": "draw"}]) for n in dir(cls) if n.startswith(("x_", "known_chain"))}
    return type("Soft", (cls,), d)


# (what is missing after the second try: `General` knows all that `Converter` does)
class Soft(soft(Latest)):
    def chain(self, p, c):
        api = p.get("DB") or p.get("AB") or p.get("SP")
        if api and not hasattr(self, "x_" + api):
            GAPS.append((key(Refuse("effect " + api, p.line)), p.line[:300]))
            sub = p.get("SubAbility")
            return [{"do": "draw"}] + (self.run(sub, c) if sub in self.svars else [])
        return super().chain(p, c)


def gaps(forge, name):
    """[(part, line)] of a card."""
    global GAPS
    GAPS = []
    from_forge.Converter = Soft
    try: forge.convert(name)
    except Refuse as x: GAPS.append((key(x), f"{x}"[:300]))
    except RecursionError: GAPS.append(("recursion", ""))
    finally: from_forge.Converter = Converter
    return GAPS


def precons(forge):
    """{deck: ([commanders], {card: count})} of Forge's Commander precons."""
    out = {}
    for f in sorted((forge.root / "forge-gui/res/quest/commanderprecons").glob("*.dck")):
        l, part, com = {}, "", []
        for x in f.read_text(encoding="utf-8", errors="replace").splitlines():
            if x.startswith("["): part = x.lower()
            elif part in ("[main]", "[commander]") and (m := re.match(r"(\d+) ([^|]+)", x)):
                n = m[2].strip().rstrip("+"); l[n] = l.get(n, 0) + int(m[1])
                if part == "[commander]": com.append(n)
        if sum(l.values()) >= 90: out[f.stem] = (com, l)
    return out


def digital():
    """Cards that were never printed (tools/library.py --digital): in no paper deck, so they don't count."""
    return set((pathlib.Path(__file__).with_name("digital.txt")).read_text(encoding="utf-8").split("\n")) - {""}


BASIC = re.compile(r"(Snow-Covered )?(Plains|Island|Swamp|Mountain|Forest)$|Wastes$")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--show"); ap.add_argument("--decks", action="store_true"); ap.add_argument("--deck"); ap.add_argument("--n", type=int, default=40)
    ap.add_argument("--alone", action="store_true", help="with --show: only cards that miss nothing else"); ap.add_argument("--quick", action="store_true", help="precons only, not all of Forge")
    a = ap.parse_args()
    forge = Forge(a.forge or ".")
    hand = by_hand()
    decks = precons(forge)
    weight = collections.Counter()
    for d, (com, l) in decks.items():
        for n in l:
            if not BASIC.match(n): weight[n] += (10 if "[BLC] [2024]" in d else 3) * (3 if n in com else 1)
    ok, no = set(), {}
    names = set(weight)
    every = []
    screen, wrong = digital(), set(json.loads(pathlib.Path(__file__).with_name("refuse.json").read_text(encoding="utf-8")))
    if not a.quick:
        for p in forge.cards.rglob("*.txt"):
            n = re.findall(r"^Name:(.*)$", p.read_text(encoding="utf-8"), re.M)
            if n and n[0].strip() not in screen and "rebalanced" not in p.parts: every.append(n[0].strip())
        for n in every:
            if n not in weight and not any(n == x.split(" // ")[0] for x in ()): names.add(n)
            weight[n] += 1
    for n in names:
        if n.split(" // ")[0] in hand or BASIC.match(n): ok.add(n); continue
        if n.split(" // ")[0] in wrong: no[n] = {"wrong as it is converted": ""}; continue
        try: forge.convert(n); ok.add(n)
        except Refuse: no[n] = {k: v for k, v in gaps(forge, n)} or {"?": ""}
    if a.show:
        got = [(weight[n], n, {k: v for k, v in g.items() if a.show in k}, len(g)) for n, g in no.items() if any(a.show in k for k in g) and (not a.alone or len(g) == 1)]
        for w, n, g, k in sorted(got, key=lambda x: (-x[0], x[1]))[:a.n]: print(w, n, f"({k} parts)", *g.values(), sep=" | ")
        print(len(got)); return
    share = {d: 1 - sum(n in no for n in l) / sum(not BASIC.match(n) for n in l) for d, (_, l) in decks.items()}
    left = {d: sum(n in no for n in l) for d, (_, l) in decks.items()}
    lead = {d: not any(n in no for n in com) for d, (com, _) in decks.items()}
    if a.deck:
        for d, (com, l) in decks.items():
            if a.deck.lower() in d.lower():
                print(f"{d}: {100 * share[d]:.0f} %, commander {com} {'works' if lead[d] else 'refused'}")
                for n in l:
                    if n in no: print("  ", n, "|", " ; ".join(no[n]))
        return
    if every: print(f"all of Forge but {len(screen)} that were never printed: {sum(n in ok for n in every)} of {len(every)} ({100 * sum(n in ok for n in every) / len(every):.1f} %)")
    print(f"{len(decks)} precons: median share {100 * statistics.median(share.values()):.1f} %, median refused {statistics.median(left.values())}; commander works in {sum(lead.values())}, with at most 10 refusals too in {sum(lead[d] and left[d] <= 10 for d in decks)}")
    print("Bloomburrow:", "; ".join(f"{d.split(' [')[0]} {100 * share[d]:.0f} % ({left[d]} refused, commander {'works' if lead[d] else 'refused'})" for d in decks if "[BLC] [2024]" in d))
    if a.decks:
        for d in sorted(decks, key=lambda d: (not lead[d], left[d])): print(f"  {'*' if lead[d] else ' '} {left[d]:3} {100 * share[d]:.0f} % {d}")
        return
    done = set()
    for step in range(a.n):
        one, two = collections.Counter(), collections.Counter()
        for n, g in no.items():
            m = frozenset(g) - done
            if len(m) == 1: one[m] += weight[n]
            elif len(m) == 2: two[m] += weight[n]
        best = max([(v, k) for k, v in one.items()] + [((v + one[frozenset([x for x in k][:1])] + one[frozenset([x for x in k][1:])]) / 2, k) for k, v in two.items()], key=lambda x: (x[0], sorted(x[1])))
        cards = sorted((n for n, g in no.items() if frozenset(g) - done and frozenset(g) - done <= best[1]), key=lambda n: -weight[n])
        done |= best[1]
        print(f"{best[0]:6.0f} {len(cards):4} {' + '.join(sorted(best[1]))}   ({', '.join(cards[:4])})")
    # (at most: in practice a part is taught in some of its forms only)
    still = {n for n, g in no.items() if frozenset(g) - done}
    print(f"with all of these: median share {100 * statistics.median(1 - sum(n in still for n in l) / sum(not BASIC.match(n) for n in l) for _, l in decks.values()):.1f} %, commander works in {sum(not any(n in still for n in com) for com, _ in decks.values())}")


if __name__ == "__main__": main()
