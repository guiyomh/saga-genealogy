#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/dbread_oracle.json: what Gramps' read interface (`DbReadBase`, over SQLite) returns on example.gramps.

Records, for each table: the count, the head and tail of the handle iteration and the head of the object iteration, and a few lookups by handle and by Gramps ID; the backlinks of a sample of objects; the home person, `find_initial_person`, the media path, the researcher and the name groups. The Rust test reads the same file through `saga_calc::ReadDb` over `DbGeneric` and compares.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import TABLES, example_db, write  # noqa: E402

ITER_KEEP = 8
SAMPLE_EVERY = 97
ITER = {"Person": "people", "Family": "families", "Event": "events", "Place": "places", "Source": "sources", "Citation": "citations", "Media": "media", "Repository": "repositories", "Note": "notes", "Tag": "tags"}
COUNT = {"Person": "people", "Family": "families", "Event": "events", "Place": "places", "Source": "sources", "Citation": "citations", "Media": "media", "Repository": "repositories", "Note": "notes", "Tag": "tags"}


def table_cases(db, name):
    handles = list(db.method("iter_%s_handles", name)())
    sorted_handles = sorted(handles)
    sample = sorted_handles[::SAMPLE_EVERY]
    get = db.method("get_%s_from_handle", name)
    case = {
        "count": getattr(db, "get_number_of_" + COUNT[name])(),
        "iter_head": handles[:ITER_KEEP],
        "iter_tail": handles[-ITER_KEEP:],
        "objects_head": [obj.handle for obj in list(getattr(db, "iter_" + ITER[name])())[:ITER_KEEP]],
        "handles_sorted": sorted(db.method("get_%s_handles", name)()) == sorted_handles,
        "sample": [],
    }
    for handle in sample:
        obj = get(handle)
        entry = {"handle": handle, "backlinks": sorted([list(b) for b in db.find_backlink_handles(handle)])}
        if name != "Tag":
            gid = obj.get_gramps_id()
            found = db.method("get_%s_from_gramps_id", name)(gid)
            entry["gramps_id"] = gid
            entry["by_id_handle"] = found.handle if found else None
        case["sample"].append(entry)
    return case


def main():
    db = example_db()
    initial = db.find_initial_person()
    owner = db.get_researcher()
    data = {
        "tables": {name: table_cases(db, name) for name in TABLES},
        "default_handle": db.get_default_handle(),
        "initial_person": initial.handle if initial else None,
        "mediapath": db.get_mediapath(),
        "researcher_name": owner.get_name(),
        "name_group_keys": db.get_name_group_keys(),
        "missing_id_found": db.get_person_from_gramps_id("I99999") is not None,
    }
    write("dbread_oracle.json", data)


if __name__ == "__main__":
    main()
