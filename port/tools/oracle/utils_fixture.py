#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/utils_oracle.json: what the utilities of gramps/gen/utils/ and gramps/gen/soundex.py give on example.gramps.

Run with the oracle's Python environment, which has PyICU (`just oracle-venv`): Gramps sorts with ICU when it is installed, as it is for its users.

Records: `soundex` of every surname and of a few made-up strings; the keyword tables; the strings of `gramps/gen/utils/string.py` and the symbols; the order `GrampsLocale.sort_key` gives to every surname and given name in several locales; for every person, the `gramps/gen/utils/db.py` helpers and `probably_alive_range`, and `probably_alive` at a few dates; for every family, the marriage and divorce fallbacks; the referents and ancestors of a sample.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

SAMPLE_EVERY = 13
LOCALES = ["C", "en_US", "fr_FR", "de_DE", "sv_SE", "da_DK", "cs_CZ", "es_ES", "pl_PL", "is_IS"]
EXTRA_STRINGS = ["", "  ", "---", "O'Brien", "1abc", "ß", "\ufb01sh", "Ωmega", "Łukasz", "Müller", "Ashcraft", "Tymczak", "Pfister", "Ægir", "ÿ", "Hwang", "van der Berg"]
ALIVE_DATES = [(1800, 1, 1), (1850, 6, 15), (1900, 1, 1), (1950, 1, 1), (2000, 12, 31)]


def date_state(date):
    return None if date is None else list(date.serialize())


def handle_or_none(obj):
    return None if obj is None else obj.handle


def main():
    db = example_db()
    from gramps.gen.lib import Date  # noqa: PLC0415
    from gramps.gen.soundex import soundex
    from gramps.gen.utils import alive, db as udb, keyword, string
    from gramps.gen.utils.grampslocale import HAVE_ICU, GrampsLocale
    from gramps.gen.utils.symbols import Symbols

    assert HAVE_ICU, "run with the oracle's environment, which has PyICU"
    people = sorted(db.iter_person_handles())
    families = sorted(db.iter_family_handles())

    surnames, given = set(), set()
    for handle in people:
        person = db.get_person_from_handle(handle)
        for name in [person.get_primary_name()] + person.get_alternate_names():
            given.add(name.get_first_name())
            for surname in name.get_surname_list():
                surnames.add(surname.get_surname())
    words = sorted(surnames | given | set(EXTRA_STRINGS))

    sorting = {}
    for lang in LOCALES:
        loc = GrampsLocale(lang=lang)
        sorting[lang] = {
            "collation": loc.get_collation(),
            "order": sorted(words, key=loc.sort_key),
            "strcoll": [[a, b, loc.strcoll(a, b)] for a, b in zip(words, words[1:])][:200],
        }

    symbols = Symbols()
    data = {
        "soundex": {w: soundex(w) for w in sorted(surnames | set(EXTRA_STRINGS))},
        "keywords": keyword.get_keywords(),
        "translations": keyword.get_translations(),
        "gender": [[g, string.format_gender((g,))] for g in range(-1, 5)],
        "conf_strings": sorted([k, v] for k, v in string.conf_strings.items()),
        "family_rel_descriptions": sorted([k, v] for k, v in string.family_rel_descriptions.items()),
        "symbols": [list(s) for s in symbols.all_symbols],
        "death_symbols": [list(s) for s in symbols.death_symbols],
        "how_many_symbols": symbols.get_how_many_symbols(),
        "sorting": sorting,
        "people": {},
        "families": {},
        "referents": {},
        "ancestors": {},
    }

    for handle in people:
        person = db.get_person_from_handle(handle)
        birth = udb.get_birth_or_fallback(db, person, "<i>%s</i>")
        death = udb.get_death_or_fallback(db, person, "<i>%s</i>")
        rng = alive.probably_alive_range(person, db)
        entry = {
            "birth": [birth.handle, birth.date.format] if birth else None,
            "death": [death.handle, death.date.format] if death else None,
            "age": udb.get_age(db, person),
            "age_no_fallback": udb.get_age(db, person, fallback=False),
            "timeperiod": udb.get_timeperiod(db, person),
            "children": udb.find_children(db, person),
            "parents": sorted(udb.find_parents(db, person)),
            "witnessed": sorted(udb.find_witnessed_people(db, person)),
            "alive_range": [date_state(rng[0]), date_state(rng[1]), rng[2], handle_or_none(rng[3])],
            "alive": [],
        }
        for ymd in ALIVE_DATES:
            res = alive.probably_alive(person, db, Date(*ymd), return_range=True)
            entry["alive"].append([res[0], date_state(res[2])])
        entry["alive_limit"] = alive.probably_alive(person, db, Date(1900, 1, 1), limit=10)
        entry["alive_today"] = alive.probably_alive(person, db)
        data["people"][handle] = entry

    for handle in families:
        family = db.get_family_from_handle(handle)
        marriage = udb.get_marriage_or_fallback(db, family, "<i>%s</i>")
        divorce = udb.get_divorce_or_fallback(db, family)
        data["families"][handle] = {
            "marriage": [marriage.handle, marriage.date.format] if marriage else None,
            "divorce": [divorce.handle, divorce.date.format] if divorce else None,
            "primary_refs": [ref.ref for ref in udb.get_primary_event_ref_list(db, family)],
        }

    for table, getter in [("Source", udb.get_source_and_citation_referents), ("Citation", udb.get_citation_referents), ("Media", udb.get_media_referents), ("Note", udb.get_note_referents)]:
        handles = sorted(db.method("iter_%s_handles", table)())[::SAMPLE_EVERY]
        data["referents"][table] = {h: getter(h, db) for h in handles}
    events = sorted(db.iter_event_handles())[::SAMPLE_EVERY]
    data["referents"]["EventPerson"] = {h: udb.get_event_person_referents(h, db) for h in events}
    data["referents"]["EventFamily"] = {h: udb.get_event_family_referents(h, db) for h in events}

    for handle in people[::SAMPLE_EVERY]:
        seen = []
        udb.for_each_ancestor(db, [handle], lambda data_, h: seen.append(h) or False, None)
        data["ancestors"][handle] = seen

    write("utils_oracle.json", data)


if __name__ == "__main__":
    main()
