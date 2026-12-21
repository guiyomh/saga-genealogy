#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/proxy_living_oracle.json: Gramps' `LivingProxyDb` and `CacheProxyDb` on the example database.

For each mode of `LivingProxyDb` (current year 2006, ten years after death, and one case with no year after death), the fixture records the people and families the proxy shows, the people and families it changes (sorted handles), the serialized data of the first of them, some backlinks, the home person and lookups by Gramps ID. It also records a `CacheProxyDb` over a `LivingProxyDb`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

BACKLINKS = ["GNUJQCL9MD64AM56OH", "66TJQC6CC7ZWL9YZ64", "004KQCGYT27EEPQHK", "d583a5ba0d50abb1949"]
GRAMPS_IDS = ["I0044", "I0001", "I2110", "I0107"]
FAMILY_IDS = ["F0017", "F0001", "F0045"]
SHOWN = 4


def serialized(obj):
    return None if obj is None else obj.serialize()


def get_or_none(fn, handle):
    try:
        return fn(handle)
    except Exception as err:  # noqa: BLE001
        return {"error": type(err).__name__}


def describe(db, proxy):
    people = sorted(proxy.get_person_handles())
    changed_people = []
    for handle in sorted(db.get_person_handles()):
        obj = proxy.get_person_from_handle(handle)
        if obj is None or obj.serialize() != db.get_person_from_handle(handle).serialize():
            changed_people.append(handle)
    changed_families = []
    for handle in sorted(db.get_family_handles()):
        obj = proxy.get_family_from_handle(handle)
        if obj is None or obj.serialize() != db.get_family_from_handle(handle).serialize():
            changed_families.append(handle)
    return {
        "number_of_people": proxy.get_number_of_people(),
        "people": people,
        "iter_people": sorted(p.handle for p in proxy.iter_people()),
        "number_of_families": proxy.get_number_of_families(),
        "changed_people": changed_people,
        "changed_families": changed_families,
        "people_data": {h: serialized(proxy.get_person_from_handle(h)) for h in changed_people[:SHOWN] + changed_people[-SHOWN:]},
        "family_data": {h: serialized(proxy.get_family_from_handle(h)) for h in changed_families[:SHOWN] + changed_families[-SHOWN:]},
        "has_person": {h: proxy.has_person_handle(h) for h in changed_people[:SHOWN]},
        "backlinks": {h: sorted(list(x) for x in proxy.find_backlink_handles(h)) for h in BACKLINKS},
        "default_handle": proxy.get_default_handle(),
        "default_person": serialized(proxy.get_default_person()),
        "by_gramps_id": {i: serialized(proxy.get_person_from_gramps_id(i)) for i in GRAMPS_IDS},
        "family_by_gramps_id": {i: serialized(proxy.get_family_from_gramps_id(i)) for i in FAMILY_IDS},
    }


def main():
    db = example_db()
    from gramps.gen.proxy import CacheProxyDb, LivingProxyDb  # noqa: PLC0415

    modes = []
    for mode in [0, 1, 2, 3, 99]:
        for years_after_death in [10, 0]:
            proxy = LivingProxyDb(db, mode, current_year=2006, years_after_death=years_after_death)
            modes.append({"mode": mode, "years_after_death": years_after_death, "result": describe(db, proxy)})
    living = LivingProxyDb(db, 1, current_year=2006, years_after_death=10)
    cache = CacheProxyDb(living)
    restricted = [h for h in sorted(db.get_person_handles()) if living.get_person_from_handle(h).serialize() != db.get_person_from_handle(h).serialize()][:SHOWN]
    cached = {
        "number_of_people": cache.get_number_of_people(),
        "people": {h: [serialized(cache.get_person_from_handle(h)), serialized(cache.get_person_from_handle(h))] for h in restricted},
        "families": {h: serialized(cache.get_family_from_handle(h)) for h in sorted(db.get_family_handles())[:SHOWN]},
        "cached": len(cache.cache_handle.data),
    }
    write("proxy_living_oracle.json", {"modes": modes, "cache": cached})


if __name__ == "__main__":
    main()
