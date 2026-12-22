#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/diff_oracle.json: `diff_dbs` of gramps/gen/merge/diff.py between example.gramps and a copy changed in known ways.

The copy, db2, gets in one transaction: a date text changed with its value kept (E0000: no difference, `diff_dates` compares values), a date value changed (E0002), a description changed (E0003), a commit with another change time only (E0004: no difference), a first name changed (I0001), a note removed (N0003: missing from the new database), a person and a tag added (missing from the old one). Records the differences, as `[class, handle, state in db1, state in db2]`, and the missing objects as `[class, handle]`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import calc_oracle  # noqa: E402


def change(db):
    from gramps.gen.db import DbTxn  # noqa: PLC0415
    from gramps.gen.lib import Name, Person, Surname, Tag  # noqa: PLC0415

    with DbTxn("diff", db) as trans:
        event = db.get_event_from_gramps_id("E0000")
        event.date.text = "29 Aug 1987, typed again"
        db.commit_event(event, trans)
        event = db.get_event_from_gramps_id("E0002")
        event.date.set_yr_mon_day(1928, 7, 10)
        db.commit_event(event, trans)
        event = db.get_event_from_gramps_id("E0003")
        event.set_description("Another description")
        db.commit_event(event, trans)
        event = db.get_event_from_gramps_id("E0004")
        db.commit_event(event, trans, 1000.0)
        person = db.get_person_from_gramps_id("I0001")
        person.primary_name.set_first_name("Changed")
        db.commit_person(person, trans)
        db.remove_note(db.get_note_from_gramps_id("N0003").handle, trans)
        person = Person()
        person.set_handle("SAGADIFF0001")
        person.set_gramps_id("I9999")
        name = Name()
        surname = Surname()
        surname.set_surname("Diff")
        name.add_surname(surname)
        person.set_primary_name(name)
        db.add_person(person, trans, set_gid=False)
        tag = Tag()
        tag.set_handle("SAGADIFFTAG1")
        tag.set_name("DiffTag")
        db.add_tag(tag, trans)


def main():
    calc_oracle.gramps_cli.load()
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    db1 = calc_oracle.example_db()
    db2 = calc_oracle.example_db()
    change(db2)
    from gramps.gen.merge.diff import diff_dbs  # noqa: PLC0415
    from gramps.cli.user import User  # noqa: PLC0415

    diffs, missing_from_old, missing_from_new = diff_dbs(db1, db2, User())
    calc_oracle.write(
        "diff_oracle.json",
        {
            "diffs": [[item, o1.handle, object_to_dict(o1), object_to_dict(o2)] for item, o1, o2 in diffs],
            "missing_from_old": [[item, obj.handle] for item, obj in missing_from_old],
            "missing_from_new": [[item, obj.handle] for item, obj in missing_from_new],
        },
    )


if __name__ == "__main__":
    main()
