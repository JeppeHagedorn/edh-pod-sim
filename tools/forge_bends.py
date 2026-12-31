"""Waterbending as a price: "while paying a waterbend cost, you can tap your artifacts and creatures to help. Each one pays for {1}."
The last class that is asked (`Latest` in tools/from_forge.py): what converts without it keeps its entry. In the engine: `Act::bends` for abilities (src/names4.rs), `Rules::bends` for the
kicker or multikicker of a spell and `Rules::bends_n` for what every cast of it costs besides (src/named7.rs)."""
import json, re
from from_forge import Refuse, KEYWORDS

# (skulk of its own is told by whom it is blocked, `k_Skulk`; what gives it to others needs the keyword)
KEYWORDS.add("skulking")


class Bends:
    bent = 0
    def __init__(self, lib, text, name=None):
        # a price that a spell may be paid is its kicker, {X} is how often it is kicked for {1}, and any other comes with every cast
        # (word for word: any other line of this kind says something else)
        end = r"(?: \|[^\n]*)?\n"
        may, must = (r"S:Mode\$ OptionalCost \| EffectZone\$ All \| ValidCard\$ Card\.Self \| ValidSA\$ Spell \| Cost\$ Waterbend<(\d+)>" + end,
                     r"S:Mode\$ RaiseCost \| ValidCard\$ Card\.Self \| Activator\$ You \| Type\$ Spell \| Cost\$ Waterbend<(\d+|X)> \| EffectZone\$ All" + end)
        if m := re.search(may, text):
            text = text.replace(m[0], f"K:Kicker:{m[1]}\n"); self.bent = 1
            text = re.sub(r"Count\$OptionalGenericCostPaid\.(\d+)\.(\d+)", r"Count$Kicked.\1.\2", text).replace("CastSA>Count$Kicked", "Count$Kicked")
            text = text.replace("Condition$ OptionalCost | ConditionOptionalPaid$ True", "Condition$ Kicked")
        elif m := re.search(must, text):
            if m[1] == "X":
                # (the number is known from how it is cast)
                text = text.replace(m[0], "K:Multikicker:1\n").replace("Count$xPaid", "Count$TimesKicked").replace(" | Announce$ X", ""); self.bent = 1
            else: text = text.replace(m[0], ""); self.bent = int(m[1]) + 1
        text = re.sub(r"(AddKeyword\$ (?:[^|\n]*& )?)Skulk(?= [&|])", r"\1Skulking", text)
        super().__init__(lib, text, name)
    def convert(self, token=False):
        e = super().convert(token)
        if self.bent:
            if "bends" in e or len({"kicker", "multikicker"} & set(e)) != (self.bent == 1): raise Refuse("cost", "waterbend")
            e["bends"] = True
            if self.bent > 1: e["bends_n"] = self.bent - 1
        return json.loads(json.dumps(e).replace("skulking", "skulk"))
    def proofread(self):
        # (the text says "Waterbend {3}: ...")
        was, self.a = self.a, [re.sub(r"Waterbend<(\w+)>", r"\1", l) for l in self.a]
        try: super().proofread()
        finally: self.a = was
    def cost(self, s, p=None):
        m = re.search(r"Waterbend<(\d+|X)>", s)
        if not m: return super().cost(s, p)
        rest = " ".join((s[:m.start()] + s[m.end():]).split())
        if re.search(r"(^|\s)(X|\d+|[WUBRG])(\s|$)", rest): raise Refuse("cost", s)
        return super().cost(f"{m[1]} {rest}".strip(), p) | {"bends": True}
