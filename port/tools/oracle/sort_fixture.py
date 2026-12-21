#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/sort_oracle.json: the order each key of gramps/gen/sort.py gives to the objects of example.gramps.

Run with the oracle's Python environment, which has PyICU (`just oracle-venv`), as the sort keys are ICU collation keys. Saga's keys are other bytes with the same order, so the fixture records the orders: each list starts from the handles in handle order and is sorted with the key, which Python's sort keeps stable. It also records `by_date_key` of every event and the birth date prefix of `by_birthdate_key` of every person, which are not collation keys.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402


def main():
    db = example_db()
    from gramps.gen.sort import Sort  # noqa: PLC0415
    from gramps.gen.utils.grampslocale import HAVE_ICU  # noqa: PLC0415

    assert HAVE_ICU, "run with the oracle's environment, which has PyICU"
    sort = Sort(db)
    people = sorted(db.iter_person_handles())
    events = sorted(db.iter_event_handles())
    places = sorted(db.iter_place_handles())
    media = sorted(db.iter_media_handles())
    data = {
        "by_last_name_key": sorted(people, key=sort.by_last_name_key),
        "by_sorted_name_key": sorted(people, key=sort.by_sorted_name_key),
        "by_birthdate_key": sorted(people, key=sort.by_birthdate_key),
        "birthdate_prefix": {h: sort.by_birthdate_key(h)[:8] for h in people},
        "by_date_key": {h: sort.by_date_key(h) for h in events},
        "by_date_order": sorted(events, key=sort.by_date_key),
        "by_event_place_key": sorted(events, key=sort.by_event_place_key),
        "by_event_description_key": sorted(events, key=sort.by_event_description_key),
        "by_event_id_key": sorted(events, key=sort.by_event_id_key),
        "by_event_type_key": sorted(events, key=sort.by_event_type_key),
        "by_place_title_key": sorted(places, key=sort.by_place_title_key),
        "by_media_title_key": sorted(media, key=sort.by_media_title_key),
        "empty": [sort.by_date_key(""), sort.by_place_title_key(""), sort.by_event_place_key(""), sort.by_event_description_key(""), sort.by_event_id_key(""), sort.by_event_type_key(""), sort.by_media_title_key("")],
    }
    write("sort_oracle.json", data)


if __name__ == "__main__":
    main()
