"""More things to trigger on, rules for attacks and blocks, and one place for each event that is replaced (damage, draws, life, tokens, counters, entering, skipped steps) (engine: src/events.rs). See tools/from_forge.py.
Empty as yet, the place for step 5. This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter
takes is never read by it, so its entry stays as it is. A method here goes first and asks `super()` for what it doesn't know."""


class Events:
    pass
