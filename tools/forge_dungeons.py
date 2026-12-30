"""Dungeons and the initiative (engine: src/dungeons.rs; the dungeons themselves are entries by hand in data/cards/common.json). See tools/from_forge.py.
This class comes into play on the second try only (`General` in tools/from_forge.py). A method here goes first and asks `super()` for what it doesn't know."""
import re

from from_forge import Refuse


class Dungeons:
    def x_TakeInitiative(self, p, c):
        if self.players(p.take("Defined"), c) != "you": raise Refuse("initiative", p.line)
        return [{"do": "initiative"}]
    def x_Venture(self, p, c):
        who, where = self.players(p.take("Defined"), c), p.take("Dungeon")
        if who != "you" or where not in (None, "Undercity"): raise Refuse("venture", p.line)
        return [{"do": "venture", **({"undercity": True} if where else {})}]
    def t_DungeonCompleted(self, p): return self.shut("completed", c=self.of_whom(p.take("ValidPlayer")))
    def known(self, v, c):
        if v == "DungeonsCompleted$Amount": return "dungeons"
        if v == "DungeonsCompleted$DifferentCardNames": return "dungeons:unlike"
        if (m := re.fullmatch(r"DungeonsCompleted\$Valid Card\.named([\w ]+)", v)): return "dungeons:" + m[1]
        return super().known(v, c)
