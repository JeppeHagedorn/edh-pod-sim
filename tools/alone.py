#!/usr/bin/env python3
"""Which cards count on a rule that only another card at the table switches on? (src/tests/alone.rs)

  python3 tools/alone.py              all tests: once to note which cards come up in each, once with nothing on but what these ask for; for each test that then fails the flags of `Any`
                                      that would mend it, one by one (some ten minutes)
  python3 tools/alone.py names2:: ... only these
"""
import collections, os, pathlib, re, subprocess, sys
ROOT = pathlib.Path(__file__).resolve().parent.parent
def build():
    r = subprocess.run(["cargo", "test", "--profile", os.environ.get("PROFILE", "quick"), "--lib", "--no-run"], cwd=ROOT, capture_output=True, text=True)
    if r.returncode: sys.exit(r.stderr[-3000:])
    return re.search(r"Executable .*\((.*)\)", r.stderr)[1]
def run(exe, tests, exact=False, **env):
    r = subprocess.run([exe, *tests, *(["--exact"] if exact else [])], cwd=ROOT, capture_output=True, text=True, env={**os.environ, "RUST_MIN_STACK": "67108864", **env})
    return set(re.findall(r"^test (\S+) \.\.\. FAILED", r.stdout, re.M)) | ({"(it crashed)"} if "test result" not in r.stdout else set())
# (looked at: habits of a pilot that only decks of that kind need, or a situation that the test makes by hand and no card in it: a Ring, a triple strike, a debt; or a card that is only asked for its price)
KNOWN = set("""tests::late::colours_come_off tests::late::the_price_knows_the_target tests::named5_read::r260_auspicious_starrix tests::named5_read::r268_locke tests::alena::lands_that_are_still_needed_are_not_discarded tests::alena::tapped_lands_are_untapped_first tests::alexios::damage_triggers_count_the_damage_really_dealt
tests::axonil::without_him_the_pings_wait_for_the_end_step tests::ivy_meets::persist_brings_back_every_card_of_the_pile tests::kastral::pariah_goes_on_what_can_not_be_destroyed
tests::lasting::a_rule_beside_emblems tests::names::an_illusion_is_enchanted tests::repairs::defense_of_the_heart_finds_the_combo
tests::seat_rules::a_giver_doesnt_save_itself tests::sephiroth::diamond_city_shields_a_creature tests::sephiroth::lion_sash_stays_a_creature
tests::sephiroth::scope_and_lens_and_bitterthorn tests::sephiroth::vincents_counter_comes_first tests::sephiroth::what_is_modified
tests::staples::checked::a_pact_comes_before_the_remora tests::steps::decayed_by_a_counter tests::vren::ring_one_no_bigger_blocker
tests::vren::ring_three_takes_the_blocker tests::vren::ring_two_to_four tests::xyris::a_spirit_guide_only_with_something_to_cast
tests::xyris::a_tutor_in_the_turn_before tests::xyris::a_wheel_waits_for_nobody_who_is_far_away tests::xyris::from_the_beacon_without_the_tax
tests::xyris::nine_snakes_and_an_ascension_are_a_danger tests::xyris::nobody_is_advised_to_feed_the_others tests::xyris::the_discovery_before_the_winds""".split())
exe = os.environ.get("EXE") or build(); names = sys.argv[1:]
if "SKIP_NOTE" not in os.environ:
    for f in (ROOT / "target/alone").glob("*"): f.unlink()
    print("noting:", sorted(run(exe, names, ALONE="note")) or "all pass", flush=True)
bad = sorted(run(exe, names, ALONE="play") - KNOWN); print(len(bad), "more count on something else", flush=True)
text = (ROOT / "src/db.rs").read_text(); i = text.index("pub struct Any {"); flags = re.findall(r"pub (\w+): bool", text[i:text.index("\n}\n", i)])
cure = collections.defaultdict(list)
for f in flags if bad else ():
    left = run(exe, bad, True, ALONE="play", ALONE_AND=f)
    for t in bad:
        if t not in left: cure[t].append(f)
for t in bad: print(t, "|", " or ".join(cure[t]) or "no single flag", "|", "; ".join((ROOT / "target/alone" / t.replace("::", ".")).read_text().split("\n"))[:200] if (ROOT / "target/alone" / t.replace("::", ".")).exists() else "")
