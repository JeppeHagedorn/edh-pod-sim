"""Counters of every kind, costs in parts, mana: a list of kind -> number beside `counters` and `charge`, only made when it is used (engine: src/tally.rs). See tools/from_forge.py.
Empty as yet, the place for step 4. This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter
takes is never read by it, so its entry stays as it is. A method here goes first and asks `super()` for what it doesn't know."""


class Costs:
    pass
