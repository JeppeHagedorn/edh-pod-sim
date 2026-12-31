#!/usr/bin/env python3
"""How good is tools/from_forge.py? It converts the cards that were mapped by hand and compares.

  python3 tools/forge_measure.py --forge DIR                    shares for both halves, reasons of refusal, and unseen decks
  python3 tools/forge_measure.py --forge DIR --diff dev|held     the entries that differ, both ways of writing them
  python3 tools/forge_measure.py --forge DIR --only dev          nothing about the other half
  ... --lists FILE...     more deck lists besides Forge's own Commander precons

A card belongs to the held-out half if the first hex digit of sha1(name) is 8 or more: those entries weren't looked at while the converter was
written. The comparison leaves out what is for the pilot (value, play, ...) and knows different ways to write the same rule as one.
"""
import argparse, collections, hashlib, json, os, pathlib, re, statistics, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from from_forge import Forge, Refuse, ROOT, by_hand, deck_list, KEYWORDS   # noqa: E402
from forge_lines import text_keywords   # noqa: E402

HINTS = {"value", "prize", "play", "note", "later", "noted", "looped", "overrun", "trick", "needs", "wait", "before_end", "lurks", "big_x", "zero_x", "harm", "land_later", "mode_words", "voltron", "feeds",
         "gorges", "short_library", "rests", "toll", "helps", "mine", "from_round", "brief", "combat", "or_attack", "answer", "think", "sorcery_", "untapped", "from"}
held = lambda n: hashlib.sha1(n.encode()).hexdigest()[0] >= "8"
CREATURES = {"artifact", "enchantment", "land"}


class Same:
    """One way to write each rule."""
    def __init__(self, tokens, oracle): self.tokens, self.oracle = tokens, oracle
    def filt(self, f, harm=False, zone=False):
        out = set()
        for a in str(f).split(" | "):
            w = set(a.split())
            subs = {x for x in w if x[:1].isupper()}
            if len(subs) > 1 and len(w) == len(subs):
                for x in subs: out.add(x)
                continue
            w -= {"any", "permanent", "foe", "ours"}
            if zone: w -= {"you"}
            if harm: w -= {"opp", "you"}
            if "fighting" in w: out |= {" ".join(sorted(w - {"fighting"} | {x})) for x in ("attacking", "blocking")}; continue
            if subs: w -= {"creature"}
            if {"noninstant", "nonsorcery"} <= w: w = w - {"noninstant", "nonsorcery"} | {"card-permanent"}
            if "nonland" in w and w & {"creature", "instant", "sorcery", "planeswalker"}: w -= {"nonland"}
            out.add(" ".join(sorted(w)) or "any")
        return " | ".join(sorted(out))
    def num(self, n):
        if isinstance(n, (int, float)): return n
        s = str(n)
        if " if " in s:
            a, b = s.split(" if ", 1)
            return f"{self.num(int(a) if a.isdigit() else a)} if {self.cond(b)}"
        s = {"opp_tapped_lands": "#land opp tapped", "legendary_creatures": "#creature legendary you", "gy#any": "gy#any"}.get(s, s)
        s = re.sub(r"((?:\w*#))([^#+*]+?)(?= if | \+ | \* |$)", lambda m: m[1] + self.filt(m[2], zone=m[1].startswith(("gy", "hand"))), s)
        return s
    def cond(self, c):
        s = []
        for x in str(c).split(" and "):
            x = {"#commander you >= 1": "commander", "attackers <= 1": "attacks_alone"}.get(x, x)
            m = re.fullmatch(r"(not )?(.*?)( >= | <= )(\d+)", x)
            s.append((m[1] or "") + str(self.num(m[2])) + m[3] + m[4] if m else x)
        return " and ".join(sorted(s))
    def sel(self, s, harm):
        if s in ("each bearer", "bearer"): return "bearer"
        if s in ("any_target", "self", "it", "opps", "players", "you", "that_player", "its_controller", "its_owner", "weak_opp", "low_opp", "other_opps", "random_opp", "blocker"): return {"weak_opp": "opp!", "low_opp": "opp!"}.get(s, s)
        if s.startswith("each "): return "each " + self.filt(s[5:])
        return "target " + self.filt(s, harm)
    def fxs(self, l):
        out = []
        for x in l or []: out += self.fx(x)
        # the order matters only between things that depend on each other; pumps and counters on the same thing don't
        return out
    def fx(self, x):
        x = {k: v for k, v in x.items() if k not in HINTS}
        do = x["do"]
        n = self.num(x.get("n", 1))
        J = lambda *a: [json.dumps(a, sort_keys=True)]
        deep = lambda l: self.fxs(l)
        if do in ("aim", "aim_trick", "mark", "aim_fighter"):
            f = x.get("f", "creature")
            y = [y.replace('"it"', '"T"') for y in deep(x.get("fx"))]
            if y and y[0].startswith('["remove"') and '"T"' in y[0]: return [y[0].replace('"T"', json.dumps("target " + self.filt(f, True)))] + y[1:]
            return ["TARGET " + self.filt(f, True) + (" may" if x.get("may") else "") + ":"] + y
        if do in ("pump", "counters", "tap", "untap", "keyword_counter"):
            to = self.sel(x.get("to", "self"), True)
            y = {k: (self.num(v) if k in "ptn" else " ".join(sorted(v.split())) if k == "kw" else v) for k, v in x.items() if k not in ("to", "do")}
            if do == "counters" and y.get("n") == 1: y.pop("n")
            if to.startswith("target "): return ["TARGET " + to[7:] + ":"] + J(do, y, "T")
            return J(do, y, to)
        if do == "pump_attacker": return ["TARGET " + self.filt(join2(x.get("f", ""), "creature"), True) + ":"] + J("pump", {k: self.num(v) if k in "pt" else v for k, v in x.items() if k in ("p", "t", "kw")}, "T")
        if do in ("wane", "grow_one", "blight_n"): return ["TARGET " + self.filt(x.get("f", "creature"), True) + (" may" if x.get("may") else "") + ":"] + J("counters", {} if n == 1 and do == "grow_one" else {"n": n if do == "grow_one" else -n if isinstance(n, int) else n}, "T")
        if do == "remove_many": return J("remove", x["how"], "target " + self.filt(x["f"], True)) * x["n"]
        if do == "cant_block" and isinstance(x.get("max"), int) and x["max"] > 99: return ["TARGET " + self.filt(x["f"], True) + ":"] + J("pump", {"kw": "cant_block"}, "T")
        if do == "exile_graveyard_card": return self.fx({"do": "exile_from_graveyard", "f": "any"})
        if do in ("remove",): return J("remove", x["how"], self.sel(x["to"], True))
        if do == "damage": return J("damage", n, self.sel(x["to"], True), x.get("by_it", False))
        if do == "hit_player": return J("lose_life" if x.get("loss") else "damage", n, "opp!")
        if do == "drain_one": return J("lose_life", n, "opp!") + J("life", n, "you")
        if do == "drain": return J("lose_life", n, "opps") + J("life", n, "you")
        if do in ("lose_life", "life", "draw", "discard", "mill", "discard_random"): return J(do, n, self.sel(x.get("who", "you"), True))
        if do == "target_player":
            y = deep(x["fx"])
            return [z.replace('"that_player"', '"opp!"') for z in y]
        if do == "choose_two":
            m = x["of"]
            return self.fx({"do": "choose", "of": [m[i] + m[j] for i in range(len(m)) for j in range(i + 1, len(m))]})
        if do in ("choose", "pick_one", "choose_any", "choose_two", "opp_chooses"): return [do.replace("pick_one", "choose"), json.dumps(sorted(json.dumps(deep(m)) for m in x["of"]))]
        if do == "token" or do == "attacking_token":
            return J(do, self.token(x["name"]), n, x.get("tapped", False), x.get("who", "you"), x.get("until"))
        if do in ("regrow", "recover", "raise", "reanimate", "raise_tapped"):
            to = "battlefield" if do in ("reanimate", "raise_tapped") else x.get("to", "hand")
            return J("from graveyard", to, self.filt(x.get("f", "creature" if do == "reanimate" else "any"), zone=True), n, x.get("counters", 0), do == "raise_tapped")
        if do in ("tutor", "fetch_best", "seek", "search", "fetch"):
            to = "battlefield" if do == "fetch" else x.get("to", "hand")
            return J("from library", to, self.filt(x.get("f", "any"), zone=True), n, x.get("tapped", False))
        if do in ("take", "dig"): return J("top", x["n"], x.get("take", 1), self.filt(x.get("f", "any"), zone=True))
        if do == "if": return J("if", self.cond(x["c"]), deep(x["then"]), deep(x.get("else")))
        if do == "may":
            y = deep(x["fx"])
            return y[:-1] + [y[-1]] if y else []
        if do in ("may_pay", "pay_for", "pay_spare"): return J("may_pay", x["cost"], deep(x.get("fx") or x.get("then")))
        if do == "rummage" : return J("rummage", x["discard"], x["draw"])
        if do in ("fasten", "attach_new"): return J("attach", self.filt(x.get("f", "creature"), True))
        if do == "proliferate" or do == "monarch": return J(do)
        out = {}
        for k, v in x.items():
            if k in ("fx", "then", "else", "paid"): out[k] = deep(v)
            elif k == "f": out[k] = self.filt(v, True)
            elif k == "of" and isinstance(v, str): out[k] = self.sel(v, False)
            elif k in ("n", "unless"): out[k] = self.num(v)
            elif k == "may": continue
            else: out[k] = v
        if out.get("n") == 1: del out["n"]
        return [json.dumps(out, sort_keys=True)]
    def token(self, name):
        t = self.tokens.get(name, {"?": name})
        d = {k: v for k, v in t.items() if k not in HINTS and v not in ("", [], None)}
        if "kw" in d: d["kw"] = " ".join(sorted(d["kw"].split()))
        d["type"] = " ".join(sorted(d.get("type", "").replace(" — ", " ").split()))
        d["colors"] = "".join(sorted(d.get("colors", "")))
        for k in ("trig", "act", "mana", "stat"):
            if k in d: d[k] = self.list(k, d[k])
        return json.dumps(d, sort_keys=True)
    def list(self, k, l):
        out = []
        for x in l:
            y = {}
            for a, b in x.items():
                if a in HINTS: continue
                if a in ("do",): y[a] = self.fxs(b)
                elif a == "f": y[a] = self.filt(b)
                elif a == "if": y[a] = self.cond(b)
                elif a in ("sac_f", "tap_f", "gy_exile"): y[a] = [self.filt(b.get("f", "any"), zone=True), b.get("n", 1)]
                elif a == "pitch": y[a] = self.filt(b, zone=True)
                elif a in ("p", "t", "n", "count", "less"): y[a] = self.num(b)
                elif a == "kw": y[a] = " ".join(sorted(b.split()))
                elif a == "c" and k == "mana" and len(b) <= 5 and b.isupper(): y[a] = "".join(sorted(b))
                elif a == "only": y[a] = self.filt(b, zone=True)
                elif a == "batch" or (a == "sorcery" and "loyalty" in x): continue
                else: y[a] = b
            if k == "act" and y.get("cost") in ("", "{0}"): y.pop("cost")
            if y.get("f") == "any": y.pop("f")
            if k == "stat" and y.get("f") == "this": y.pop("f")
            if k == "mana" and "per" in y: y["count"] = "#" + self.filt(y.pop("per"))
            if k == "mana" and y.get("n") == 1: y.pop("n")
            if y.get("on") == "attack_with": y["on"] = "attack_with"
            if y.get("on") in ("hit", "hit_any", "attack", "attack_with", "die", "enter", "grave", "cast", "damaged") and y.get("f") == "bearer" : pass
            if "if" in y and k in ("act", "trig"):
                # "there is something to target" is plain from the effect
                t = [z for z in y["if"].split(" and ") if not (re.fullmatch(r"(#|gy#|allgy#)(.*) >= 1|(charge) >= 1", z) and re.sub(r"^(all)?(gy)?#| >= 1$| (opp|you)\b|\b(opp|you) ", "", z) in " ".join(map(str, y.get("do", []))))]
                y.pop("if")
                if t: y["if"] = " and ".join(t)
            if y.get("on") == "attack_with" and y.get("f") == "creature you" or y.get("on") == "attack_group" and y.get("f") == "you": y["on"] = "attack_with"; y["f"] = "you"
            out.append(json.dumps(y, sort_keys=True))
        if k == "trig":
            # "this creature or another": two triggers, or one
            for on in ("enter", "die"):
                for x in list(out):
                    y = json.loads(x)
                    if y.get("on") != on or "other" not in y.get("f", "").split(): continue
                    z = json.dumps({a: b for a, b in y.items() if a not in ("f",)} | {"on": on + "_self"}, sort_keys=True).replace("true]", "false]")
                    if z in [q.replace("true]", "false]") for q in out]:
                        out = [q for q in out if q != x and q.replace("true]", "false]") != z]
                        out.append(json.dumps(y | {"f": " ".join(w for w in y["f"].split() if w != "other")}, sort_keys=True))
        return sorted(out)
    def entry(self, name, e):
        """{field: canonical value}"""
        o = self.oracle.get(name, {})
        out = {}
        kw = set((e.get("kw") or "").split()) | set(text_keywords(o.get("text", "")))
        for k, v in e.items():
            if k in HINTS or k == "kw" or v in (False, None, [], ""): continue
            if k in ("trig", "act", "mana", "stat"): v = self.list(k, v)
            elif k == "spell": v = self.fxs(v)
            elif k == "chapters": v = [self.fxs(x) for x in v]
            elif k == "pick_one": k, v = "spell", ["choose", json.dumps(sorted(json.dumps(self.fxs(m)) for m in v))]
            elif k == "equip":
                v = {a: (self.num(b) if a in "pt" else " ".join(sorted(b.split())) if a == "kw" else self.filt(b, True) if a == "aura" else b) for a, b in v.items() if a not in HINTS}
                if v.get("cost") in ("", "{0}") and "aura" in v: v.pop("cost")
            elif k in ("tapped_unless", "flash_if", "gy_cast"): v = self.cond(v)
            elif k in ("less",): v = [self.filt(v["f"], zone=True), self.num(v.get("n", 1))]
            elif k in ("less_self", "counters", "charges", "pt"): v = self.num(v)
            elif k in ("cycle_to", "sac_cost", "give_flash", "cast_top", "no_attack"): v = self.filt(v, zone=True)
            out[k] = v
        if "cycle_do" in e:
            # "discard this card" with a cost of its own
            out.pop("cycle_do"); c = out.pop("cycle")
            out["act"] = sorted(out.get("act", []) + self.list("act", [{"cost": c, "zone": "hand", "do": e["cycle_do"]}]))
        if "tapped_unless" in out: out["tapped_unless"] = re.sub(r"\b ?other\b", "", out["tapped_unless"]).replace("# ", "#")
        if e.get("split_second"): kw -= {"uncounterable"}
        if kw: out["kw"] = " ".join(sorted(kw))
        return json.loads(json.dumps(out))


def join2(a, b): return a if b in a.split() else (a + " " + b).strip()


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--diff"); ap.add_argument("--only"); ap.add_argument("--lists", nargs="*", default=[])
    ap.add_argument("--reasons", type=int, default=30); ap.add_argument("--no-decks", action="store_true"); ap.add_argument("--from", type=int, default=0, dest="start"); ap.add_argument("--n", type=int, default=9999)
    ap.add_argument("--json", help="every result as JSON"); ap.add_argument("--grep", help="with --diff: only cards whose refusal or name matches")
    a = ap.parse_args()
    forge = Forge(a.forge or ".")
    hand = by_hand()
    oracle = json.loads((ROOT / "data/oracle.json").read_text(encoding="utf-8"))
    log = {}
    memo = {}
    def convert(n):
        if n not in memo:
            try: memo[n] = forge.convert(n)[0]
            except Refuse as x: memo[n] = x
        return memo[n]
    for half in ("dev", "held"):
        if a.only and half != a.only: continue
        names = [n for n in hand if held(n) == (half == "held") and "Basic Land" not in oracle.get(n, {}).get("type", "")]
        got = {n: convert(n) for n in names}
        done = [n for n in names if not isinstance(got[n], Refuse)]
        same = Same({**forge.have, **forge.new}, oracle)
        eq, differ, blank = [], [], []
        for n in done:
            x, y = same.entry(n, got[n]), same.entry(n, hand[n])
            if x == y: eq.append(n)
            elif hand[n].get("blank"): blank.append(n)
            else: differ.append((n, x, y))
        print(f"{half}: {len(names)} cards by hand, converted {len(done)} ({100 * len(done) / len(names):.1f} %), of these the same {len(eq)} ({100 * len(eq) / max(1, len(done)):.1f} %), different {len(differ)}, blank by hand {len(blank)}")
        log[half] = dict(names=len(names), converted=done, same=eq, differ=[d[0] for d in differ], blank=blank, refused={n: [g.what, g.part] for n, g in got.items() if isinstance(g, Refuse)})
        if a.diff == half:
            for n, x, y in differ[a.start:a.start + a.n]:
                if a.grep and not re.search(a.grep, n): continue
                print("==", n, "|", (oracle.get(n, {}).get("text") or "").replace("\n", " / ")[:400])
                for k in sorted(set(x) | set(y)):
                    if x.get(k) != y.get(k): print("   forge", k, x.get(k)); print("   hand ", k, y.get(k))
        elif a.reasons and not a.diff:
            c = collections.Counter(g.what for g in got.values() if isinstance(g, Refuse))
            print("  refused:", "; ".join(f"{k} {v}" for k, v in c.most_common(a.reasons)))
    if a.no_decks or a.diff: return
    decks = {}
    d = forge.root / "forge-gui/res/quest/commanderprecons"
    for f in sorted(d.glob("*.dck")):
        l, part = {}, ""
        for x in f.read_text(encoding="utf-8", errors="replace").splitlines():
            if x.startswith("["): part = x.lower()
            elif part in ("[main]", "[commander]") and (m := re.match(r"(\d+) ([^|]+)", x)): n = m[2].strip().rstrip("+"); l[n] = l.get(n, 0) + int(m[1])
        if sum(l.values()) >= 90: decks[f.stem] = l
    precons = list(decks)
    for f in a.lists: decks[pathlib.Path(f).stem] = deck_list(pathlib.Path(f).read_text(encoding="utf-8"))
    basic = re.compile(r"(Snow-Covered )?(Plains|Island|Swamp|Mountain|Forest)$|Wastes$")
    rows, why, unseen = {}, collections.Counter(), {}
    for name, l in decks.items():
        cards = [n for n in l if not basic.match(n)]
        old = [n for n in cards if n.split(" // ")[0] in hand]
        new = {n: convert(n) for n in cards if n not in old}
        for n, g in new.items(): unseen[n] = g
        no = [n for n, g in new.items() if isinstance(g, Refuse)]
        rows[name] = (len(cards), len(old), len(new) - len(no), len(no))
    for g in unseen.values():
        if isinstance(g, Refuse): why[g.what] += 1
    p = [rows[n] for n in precons]
    share = lambda r: (r[1] + r[2]) / r[0]
    print(f"{len(precons)} precon decks, {len(unseen)} different unmapped cards: {sum(not isinstance(g, Refuse) for g in unseen.values())} converted ({100 * sum(not isinstance(g, Refuse) for g in unseen.values()) / max(1, len(unseen)):.1f} %)")
    m = statistics.median
    print(f"  a deck (nonbasic cards, median {m(r[0] for r in p)}): mapped already {m(r[1] for r in p)}, converted {m(r[2] for r in p)}, refused {m(r[3] for r in p)}; playable share median {100 * m(map(share, p)):.0f} %")
    for w, n in (("best", max(precons, key=lambda n: share(rows[n]))), ("worst", min(precons, key=lambda n: share(rows[n])))): print(f"  {w}: {n}: {rows[n]} {100 * share(rows[n]):.0f} %")
    for n in decks:
        if n not in precons: print(f"  {n}: {rows[n][0]} nonbasic cards, mapped already {rows[n][1]}, converted {rows[n][2]}, refused {rows[n][3]} ({100 * share(rows[n]):.0f} %)")
    print("  refused:", "; ".join(f"{k} {v}" for k, v in why.most_common(a.reasons)))
    if a.json:
        log["decks"] = rows
        log["unseen"] = {n: ([g.what, g.part] if isinstance(g, Refuse) else g) for n, g in unseen.items()}
        log["tokens"] = forge.new
        pathlib.Path(a.json).write_text(json.dumps(log, indent=1, ensure_ascii=False), encoding="utf-8")


if __name__ == "__main__": main()
