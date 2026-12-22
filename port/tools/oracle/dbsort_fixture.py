#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/dbsort_oracle.json: the sorted handle lists of Gramps' SQLite database (`get_*_handles(sort_handles=True)`, gramps/plugins/db/dbapi/dbapi.py) on example.gramps, and through a proxy; and the order of the place tree cursor (`get_place_tree_cursor`).

Run with the oracle's Python environment, which has PyICU (`just oracle-venv`), as SQLite sorts with the locale's ICU collation. The proxy is a `LivingProxyDb` that hides the people living in 2006 (ten years after death), whose lists Gramps takes from the base database and filters (gramps/gen/proxy/proxybase.py).
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

SORTED = ["person", "family", "citation", "source", "place", "media", "tag"]


def main():
    db = example_db()
    from gramps.gen.proxy import LivingProxyDb  # noqa: PLC0415
    from gramps.gen.utils.grampslocale import HAVE_ICU  # noqa: PLC0415

    assert HAVE_ICU, "run with the oracle's environment, which has PyICU"
    proxy = LivingProxyDb(db, LivingProxyDb.MODE_EXCLUDE_ALL, current_year=2006, years_after_death=10)
    data = {
        "base": {name: getattr(db, "get_%s_handles" % name)(sort_handles=True) for name in SORTED},
        "place_tree": [handle for handle, _ in db.get_place_tree_cursor()],
        "proxy": {name: getattr(proxy, "get_%s_handles" % name)(sort_handles=True) for name in SORTED},
    }
    write("dbsort_oracle.json", data)


if __name__ == "__main__":
    main()
