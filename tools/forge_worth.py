"""What a converted permanent is worth to the pilot, where the engine's own estimate (src/db.rs, `engine`) can't tell: it gives any trigger the same points and nothing to
what a card lends to others, doubles or prevents. A card that is worth no more on the battlefield than in hand is never cast.

Rough on purpose: how often a round it happens, times what it does then, in the pilot's points (a card 1.5, a small creature 1.4)."""
import re

ROUNDS = 3.0     # rounds that count, the later ones less
LEAST = 3.0      # more than any card in hand (2.0), and enough to be cast before something small
MOST = 7.0


def size(n):
    if isinstance(n, int): return n
    return 2.0 if not str(n).startswith("-") else -2.0


def gain(x):
    """One time that this effect happens."""
    if isinstance(x, list): return sum(map(gain, x))
    do, n, who = x.get("do"), size(x.get("n", 1)), x.get("who", "you")
    side = {"you": 1, "players": 0.3, "opps": -1, "that_player": 0, "its_controller": 0}.get(who, 0.5)
    if do in ("may", "watch", "aim", "times", "later", "target_player", "may_pay", "each_opp", "tally", "unless_pays"): return gain(x["fx"]) * (0.7 if do in ("may_pay", "unless_pays") else 1.5 if do == "each_opp" else 1)
    if do == "if": return 0.7 * gain(x["then"]) + 0.3 * gain(x.get("else", []))
    if do in ("choose", "choose_any", "choose_two"): return 0.3 + max(map(gain, x["of"]))
    if do in ("may_pitch", "sac_self_then"): return 0.5 * gain(x["then"])
    if do in ("draw", "connive", "investigate"): return 1.5 * n * side
    if do == "rummage": return 0.8
    if do in ("token", "attacking_token", "sized_token", "amass"): return 1.4 * max(1, min(n, 4)) * side if do != "sized_token" else 2.5
    if do == "copy_token": return 2.5
    if do in ("counters", "double_counters"): return (2.5 if str(x.get("to", "")).startswith("each") else 1.0) * (1 if n > 0 else -1 if x.get("to", "self") == "self" else 1)
    if do == "life": return min(0.25 * n, 1.2) * side
    if do == "lose_life": return -0.35 * n * side
    if do == "drain": return 0.7 * n
    if do == "damage": return -0.35 * n if x.get("to") == "you" else 0.5 * n
    if do in ("search", "fetch", "tutor", "explore", "sight", "dig", "take", "impulse", "recover", "regrow", "raise", "revive"): return 1.8
    if do in ("add_mana", "add_any"): return 0.8 * n
    if do in ("cascade", "discover", "cast_freely", "cast_from_hand", "return_dead", "put_from_hand", "extra_turn"): return 3.0
    if do == "remove": return 2.2 if x.get("to") != "self" else 0.0
    if do == "discard": return -1.0 * side
    if do == "sacrifice": return -1.2 * side
    if do in ("scry", "surveil", "mill", "untap", "tap", "charge"): return 0.4
    return 0.8


def often(t):
    """How often it triggers in a round of the table."""
    on, f = t["on"], t.get("f", "").split()
    if on in ("enter_self", "cast_self", "leave", "turned_up"): return 0
    k = {"upkeep": 1, "end": 1, "main": 1, "combat": 1, "any_upkeep": 3, "any_end": 3, "draw_step": 3, "attack_with": 0.9, "attack_group": 0.8, "attack": 1.4, "attack_player": 1, "hit": 1, "hit_any": 0.9, "play_land": 0.9, "draw": 1.3,
         "cast": 1.3, "enter": 1, "die": 0.7, "lost_life": 2, "searched": 0.6, "expend": 0.5, "magecraft": 0.5}.get(on, 0.6)
    if on == "enter" and "land" not in f: k = 0.8
    if on == "cast" and set(f) & {"creature", "noncreature", "artifact", "enchantment"}: k = 0.7
    if on == "cast" and set(f) & {"instant", "sorcery"}: k = 0.5
    if on == "cast" and "opp" in f: k *= 2
    if "if" in t and re.search(r"[<>]=|second", t["if"]): k *= 0.6
    if "pay" in t: k *= 0.6
    return min(k, 1) if t.get("once") else k


def lent(e):
    """What it does through others, or to what happens: nothing of this counts for the engine."""
    v = 0.0
    for l in e.get("lend", []):
        v += sum(ROUNDS * min(often(t) * 1.5 or 0.9, 2) * max(gain(t["do"]), 0.4) for t in l.get("trig", [])) + sum(ROUNDS * max(gain(a["do"]), 0.4) for a in l.get("act", []))
    if e.get("token_times", 0) > 1: v += 4.0
    v += 3.0 * len(e.get("growth", []))
    for d in e.get("damage", []): v += 0.0 if d.get("to") == "this" else 3.5 if d.get("times", 1) > 1 or d.get("plus", 0) > 0 else 2.5
    v += 2.2 * e.get("extra_lands", 0) + 1.5 * e.get("all_lands", 0)
    if "untap_others" in e: v += 3.0
    # (what replaces life gained or cards drawn, and what makes triggers happen once more)
    v += 3.0 * ("gain_times" in e) + 4.0 * ("draw_times" in e) + 3.0 * len(e.get("twice", [])) + 2.0 * sum((1.0 if p.get("lands") else 0) + (1.5 if p.get("f") else 0) for p in e.get("permits", []))
    # (tools/forge_events.py: what enters tapped, dies otherwise, is drawn otherwise)
    v += 2.5 * bool(e.get("arrivals")) + sum(1.5 + 2.0 * gain(x.get("do", [])) for x in e.get("falls", []) if x["f"] != "this") + sum(4.0 if x["who"] == "opps" else 3.0 if x["who"] == "you" else 1.0 for x in e.get("instead", [])) + sum(3.5 if m.get("swap") else 3.0 if m.get("name") else 0.5 for m in e.get("mints", []))
    v += 2.5 * bool({"opp_creatures_tapped", "opp_lands_tapped", "opp_tapped"} & set(e.get("laws", "").split())) + 1.5 * bool(e.get("lands_ready"))
    for x in e.get("dues", []): v += x["n"] * (1.5 if x["who"] == "opps" else 0.8) * (1 if "f" in x or x["who"] == "waiting" else 1.3)
    if "tap_all" in e: v += 1.5
    if "tap_times" in e: v += 3.0 + e["tap_times"][1]
    v += 1.0 * bool(e.get("no_gain_opps")) + 1.0 * bool(e.get("many"))
    if "lend_any" in e or "lend_convoke" in e or "lend_improvise" in e: v += 2.0
    return v


def usual(e):
    """The engine's own estimate."""
    v = sum(0 if t["on"] in ("enter_self", "cast_self") else 0.7 if t["on"] in ("die_self", "targeted", "block", "grave_self") else 3.0 if t["on"] == "upkeep" else 1.5 if t["on"] in ("attack_self", "hit_self") else 2.0 for t in e.get("trig", []))
    v += sum(not a.get("sac") and not a.get("combat") and a.get("zone", "battlefield") == "battlefield" for a in e.get("act", []))
    if "less" in e: v += 1.5 * (e["less"]["n"] if isinstance(e["less"]["n"], int) else 1)
    if "enter_with" in e or "cast_top" in e: v += 1.5
    return v + 2.0 * sum("f" in s and "zone" not in s for s in e.get("stat", []))


def draws(fx):
    """Cards that a spell brings for sure, and is it nothing else that has to wait for its moment?"""
    n = sum(size(x.get("n", 1)) for x in fx if x["do"] == "draw" and x.get("who", "you") in ("you", "players"))
    return n if all(x["do"] in ("draw", "scry", "surveil", "more_lands", "life", "lose_life", "mill", "take", "dig", "sight", "token", "rearrange", "arrange") for x in fx) else 0


def worth(e, types):
    """The `value` for the entry, or None where the engine's is as good."""
    if "Instant" in types or "Sorcery" in types:
        fx = e.get("spell", [])
        # (a spell that replaces itself: worth no more in hand than the card it brings)
        return 1.0 if draws(fx) >= 1 and not set(e) & {"kicker", "other", "flashback", "protect", "trick", "wait"} else None
    more = lent(e)
    if "Creature" in types: return round(usual(e) + more, 1) if more >= 1 else None
    # (a planeswalker: the engine counts a point for each ability, and 0.4 for each loyalty counter)
    if "Planeswalker" in types: return 6.0
    # (a Saga: its first chapter happens as it enters, the others may never come)
    if "chapters" in e and "Creature" not in types and (v := 0.8 * sum(gain(x) for x in e["chapters"][1:])) > 1: return round(min(v, 5.0), 1)
    if "Land" in types or "chapters" in e or "crew" in e: return None
    q = e.get("equip")
    if q and (not more or q.get("harm")): return None
    v = more + ROUNDS * sum(often(t) * gain(t["do"]) for t in e.get("trig", []) if "zone" not in t)
    v += sum(1.5 for a in e.get("act", []) if not a.get("sac") and "zone" not in a)
    v += sum(3.0 + (0.4 if "kw" in s else 0) for s in e.get("stat", []) if "f" in s)
    if "less" in e: v += 1.7 * (e["less"]["n"] if isinstance(e["less"]["n"], int) else 1.5)
    if "enter_with" in e or "cast_top" in e: v += 2.6
    if "evade" in e: v += 1.5
    # (nothing that stays: it does its work as it enters; or it does harm)
    if v <= 0.5: return None
    v = round(min(max(v, LEAST), MOST), 1)
    return v if v > usual(e) + 0.2 or usual(e) <= 2.0 else None


def prize(e):
    """What wearing it is worth to the pilot, for Equipment that gives its bearer an ability and nothing else (`equip.prize`): without it nothing is ever equipped with that."""
    q = e.get("equip", {})
    if not q or "aura" in q or {"p", "t", "kw", "base", "harm", "reconfigure"} & set(q) or "stat" in e: return None
    trig = [t for t in e.get("trig", []) if "bearer" in str(t.get("f", "")) or "bearer" in str(t["do"])]
    # (Worldslayer: whoever wears it loses everything as well)
    if any(x.get("do") == "remove" and str(x.get("to", "")).startswith("each") for t in trig for x in t["do"]): return None
    v = sum(ROUNDS * often(t) * max(gain(t["do"]), 0.4) for t in trig) + lent({"lend": e.get("lend", [])}) + 2.0 * ("lend_any" in e)
    return round(min(max(v, 1.0), 3.0), 1) if v > 0 else None
