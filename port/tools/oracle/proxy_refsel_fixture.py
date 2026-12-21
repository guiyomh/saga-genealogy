#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/proxy_refsel_oracle.json: Gramps 6.0.8's `ReferencedBySelectionProxyDb` on example.gramps.

Gramps has no test of this proxy. The fixture makes it over the example database with `all_people` true and false, and over a test proxy that hides the people whose Gramps ID is past `I0100` (`HidePeople`, which the Rust test defines too). For each case it records, by object type, the number of objects the proxy shows and the sorted handles of the objects of the base database it shows or of those it hides, whichever is shorter, then `find_backlink_handles` (sorted) and `has_<type>_handle` for a few objects, `find_initial_person` and `get_default_person`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

TYPES = [
    ("person", "people"),
    ("family", "families"),
    ("event", "events"),
    ("place", "places"),
    ("source", "sources"),
    ("citation", "citations"),
    ("repository", "repositories"),
    ("media", "media"),
    ("note", "notes"),
    ("tag", "tags"),
]

# Objects whose backlinks and presence the fixture records, by Gramps ID.
PROBES = [
    ("person", "I0044"),
    ("person", "I0500"),
    ("family", "F0001"),
    ("family", "F0300"),
    ("event", "E0000"),
    ("place", "P0001"),
    ("source", "S0001"),
    ("citation", "C0000"),
    ("repository", "R0002"),
    ("media", "O0000"),
    ("note", "N0000"),
]


def hide_people(db):
    """A test proxy over `db` that hides the people whose Gramps ID is past I0100, and sends `find_backlink_handles` to `db`."""
    from gramps.gen.proxy.proxybase import ProxyDbBase  # noqa: PLC0415

    class HidePeople(ProxyDbBase):
        def __init__(self, dbase):
            ProxyDbBase.__init__(self, dbase)
            self.shown = {p.handle for p in dbase.iter_people() if p.gramps_id <= "I0100"}

        def include_person(self, handle):
            return handle in self.shown

        def find_backlink_handles(self, handle, include_classes=None):
            # `DbReadBase` raises `NotImplementedError` here; Saga's `ProxyDbBase` sends it to the wrapped database.
            return self.db.find_backlink_handles(handle, include_classes)

    return HidePeople(db)


def record(proxy, base):
    """What the proxy shows of the base database."""
    out = {}
    for single, plural in TYPES:
        shown = set(getattr(proxy, f"iter_{single}_handles")())
        every = set(getattr(base, f"iter_{single}_handles")())
        out[plural] = {"count": getattr(proxy, f"get_number_of_{plural}")()}
        # The shorter of the two lists.
        if len(shown) < len(every - shown):
            out[plural]["shown"] = sorted(shown)
        else:
            out[plural]["hidden"] = sorted(every - shown)
    probes = []
    for single, gramps_id in PROBES:
        obj = getattr(base, f"get_{single}_from_gramps_id")(gramps_id)
        if obj is None:
            continue
        handle = obj.handle
        probes.append(
            {
                "type": single,
                "handle": handle,
                "has": getattr(proxy, f"has_{single}_handle")(handle),
                "backlinks": sorted([list(x) for x in proxy.find_backlink_handles(handle)]),
            }
        )
    out["probes"] = probes
    initial = proxy.find_initial_person()
    out["initial_person"] = initial.handle if initial else None
    default = proxy.get_default_person()
    out["default_person"] = default.handle if default else None
    return out


def main():
    db = example_db()
    from gramps.gen.proxy import ReferencedBySelectionProxyDb  # noqa: PLC0415

    hidden = hide_people(db)
    cases = {
        "all_people": record(ReferencedBySelectionProxyDb(db, all_people=True), db),
        "referenced_people": record(ReferencedBySelectionProxyDb(db, all_people=False), db),
        "hidden_all_people": record(ReferencedBySelectionProxyDb(hidden, all_people=True), db),
        "hidden_referenced_people": record(ReferencedBySelectionProxyDb(hidden, all_people=False), db),
    }
    write("proxy_refsel_oracle.json", cases)


if __name__ == "__main__":
    main()
