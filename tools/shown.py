"""The decks that the tools and the page take: all in data/decks except those with "hidden": true (unfinished: take the line out to show the deck)."""
import json, pathlib
def shown(root=".", also=()):
    """Their slugs, sorted; `also`: these even if they are hidden."""
    return sorted(p.stem for p in (pathlib.Path(root) / "data/decks").glob("*.json") if p.stem in also or not json.loads(p.read_text()).get("hidden"))
