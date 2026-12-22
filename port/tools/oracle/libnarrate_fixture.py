#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/libnarrate.json: the sentences of Gramps' `Narrator` (gramps/plugins/lib/libnarrate.py) on example.gramps (stage 8, batch 11).

For each option set (verbose or not, full dates or years, empty date and place strings, call names, and the report languages English, French and German, set as `Report.set_locale` sets them), and each person of `people`, the narrator's sentences: for each method, `set_subject(person)` and then two calls, the first with the person's first name and the second with a pronoun. The methods are `get_born_string`, `get_baptised_string`, `get_christened_string`, `get_died_string` (without and with the age), `get_buried_string`, `get_child_string` for each family the person is a child of (with the father's and mother's names, the father's alone and the mother's alone, displayed with the report's name displayer), and `get_married_string` for each family the person is a parent of (first and not first). `get_endnote_numbers` is a stub that names the object it is given, to show where the endnotes go. A call that raises records the class of its exception.

`example`: the runs on example.gramps, for a deterministic subset of its people: every sixteenth person in Gramps ID order, and every person with a burial, a call name, a nickname, a private record, a gender other than male or female, or a family with a relationship other than married. `changed`: the runs on a copy changed by `change`, which gives example.gramps what it lacks (baptisms, christenings, dates "about", text-only and empty dates, events without a place, people of unknown and other gender, unmarried and other relationships), for every sixth person.
"""

import json
import sys
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Option sets: a name, the report language, then the keyword arguments of `Narrator`.
OPTION_SETS = [
    ("default", "default", {}),
    ("succinct", "default", {"verbose": False}),
    ("fulldate", "default", {"use_fulldate": True}),
    ("fulldate_succinct_empty", "default", {"use_fulldate": True, "verbose": False, "empty_date": "____", "empty_place": "____"}),
    ("call_name_empty", "default", {"use_call_name": True, "empty_date": "____", "empty_place": "____"}),
    ("fr_fulldate", "fr", {"use_fulldate": True, "use_call_name": True}),
    ("fr_succinct", "fr", {"verbose": False, "empty_place": "____"}),
    ("de_fulldate_empty", "de", {"use_fulldate": True, "empty_date": "____", "empty_place": "____"}),
    ("de_succinct", "de", {"verbose": False, "use_fulldate": True}),
]


def endnote_numbers(obj):
    """The stub of `get_endnote_numbers`: the class of the object and its Gramps ID."""
    if obj is None:
        return "[None]"
    return "[%s:%s]" % (type(obj).__name__, obj.get_gramps_id())


def make_locale(db, language):
    from gramps.gen.plug.report import Report  # noqa: PLC0415

    fake = types.SimpleNamespace(database=db, doc=types.SimpleNamespace(set_rtl_doc=lambda value: None))
    locale = Report.set_locale(fake, language)
    return locale, fake._name_display


def run(func):
    try:
        return func()
    except Exception as err:  # noqa: BLE001
        return {"error": type(err).__name__}


def select_people(db):
    from gramps.gen.lib import EventType, FamilyRelType, Person  # noqa: PLC0415

    people = sorted(db.iter_people(), key=lambda p: p.get_gramps_id())
    chosen = []
    for i, person in enumerate(people):
        name = person.get_primary_name()
        types_ = set()
        for ref in person.get_event_ref_list():
            event = db.get_event_from_handle(ref.ref)
            types_.add(event.get_type().value)
        families = [db.get_family_from_handle(h) for h in person.get_family_handle_list()]
        special = (
            types_ & {EventType.BAPTISM, EventType.CHRISTEN, EventType.BURIAL}
            or name.get_call_name()
            or name.get_nick_name()
            or person.get_privacy()
            or person.get_gender() not in (Person.MALE, Person.FEMALE)
            or any(f.get_relationship() != FamilyRelType.MARRIED for f in families)
        )
        if i % 16 == 0 or special:
            chosen.append(person)
    return chosen


def change(db):
    """Change example.gramps in known ways, in Gramps ID order: one burial in three becomes a baptism and one a christening; of every seven events, one has its regular date made "about", one an empty date, one a text-only date, one no place, one its regular date cut to the year, one neither date nor place; of the people, one in five has an unknown gender and one in eleven another gender; of the families, one in four is unmarried, one a civil union and one of unknown relationship."""
    from gramps.gen.db import DbTxn  # noqa: PLC0415
    from gramps.gen.lib import Date, EventType, FamilyRelType, Person  # noqa: PLC0415

    with DbTxn("narrate", db) as trans:
        events = sorted(db.iter_events(), key=lambda e: e.get_gramps_id())
        burials = 0
        for j, event in enumerate(events):
            if event.get_type() == EventType.BURIAL:
                event.set_type(EventType([EventType.BURIAL, EventType.BAPTISM, EventType.CHRISTEN][burials % 3]))
                burials += 1
            date = event.get_date_object()
            k = j % 7
            if k == 1 and date.is_regular():
                date.set_modifier(Date.MOD_ABOUT)
            elif k == 2:
                event.set_date_object(Date())
            elif k == 3:
                date.set_as_text("sometime")
            elif k == 4:
                event.set_place_handle("")
            elif k == 5 and date.is_regular():
                date.set_yr_mon_day(date.get_year(), 0, 0)
            elif k == 6:
                event.set_date_object(Date())
                event.set_place_handle("")
            db.commit_event(event, trans)
        for i, person in enumerate(sorted(db.iter_people(), key=lambda p: p.get_gramps_id())):
            if i % 5 == 1:
                person.set_gender(Person.UNKNOWN)
            elif i % 11 == 2:
                person.set_gender(Person.OTHER)
            else:
                continue
            db.commit_person(person, trans)
        relationships = [None, FamilyRelType.UNMARRIED, FamilyRelType.CIVIL_UNION, FamilyRelType.UNKNOWN]
        for i, family in enumerate(sorted(db.iter_families(), key=lambda f: f.get_gramps_id())):
            if relationships[i % 4] is not None:
                family.set_relationship(FamilyRelType(relationships[i % 4]))
                db.commit_family(family, trans)


def runs(db, people):
    from gramps.plugins.lib.libnarrate import Narrator  # noqa: PLC0415

    out = []
    for name, language, kwargs in OPTION_SETS:
        locale, nd = make_locale(db, language)
        narrator = Narrator(db, nlocale=locale, get_endnote_numbers=endnote_numbers, **kwargs)
        out.append(
            {
                "name": name,
                "language": language,
                "options": kwargs,
                "cases": [person_record(db, narrator, nd, person) for person in people],
            }
        )
    return out


def twice(narrator, person, method):
    """`set_subject`, then the method called with the name and with a pronoun."""
    narrator.set_subject(person)
    return [run(method), run(method)]


def person_record(db, narrator, nd, person):
    record = {
        "person": person.get_gramps_id(),
        "born": twice(narrator, person, narrator.get_born_string),
        "baptised": twice(narrator, person, narrator.get_baptised_string),
        "christened": twice(narrator, person, narrator.get_christened_string),
        "died": twice(narrator, person, narrator.get_died_string),
        "died_age": twice(narrator, person, lambda: narrator.get_died_string(True)),
        "buried": twice(narrator, person, narrator.get_buried_string),
        "child": [],
        "married": [],
    }
    for handle in person.get_parent_family_handle_list():
        family = db.get_family_from_handle(handle)
        father = db.get_person_from_handle(family.get_father_handle()) if family.get_father_handle() else None
        mother = db.get_person_from_handle(family.get_mother_handle()) if family.get_mother_handle() else None
        father_name = nd.display(father) if father else ""
        mother_name = nd.display(mother) if mother else ""
        for f, m in [(father_name, mother_name), (father_name, ""), ("", mother_name)]:
            record["child"].append(
                {
                    "father": f,
                    "mother": m,
                    "text": twice(narrator, person, lambda f=f, m=m: narrator.get_child_string(f, m)),
                }
            )
    for handle in person.get_family_handle_list():
        family = db.get_family_from_handle(handle)
        narrator.set_subject(person)
        record["married"].append(
            {
                "family": family.get_gramps_id(),
                "first": run(lambda: narrator.get_married_string(family, True, nd)),
                "also": run(lambda: narrator.get_married_string(family, False, nd)),
                "default_display": run(lambda: narrator.get_married_string(family)),
            }
        )
    return record


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    data = {"example": runs(db, select_people(db))}
    changed = gramps_cli.open_db()
    gramps_cli.import_file(changed, EXAMPLE)
    change(changed)
    people = sorted(changed.iter_people(), key=lambda p: p.get_gramps_id())
    data["changed"] = runs(changed, people[::6])
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    path = DATA_DIR / "libnarrate.json"
    path.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"wrote {path.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
