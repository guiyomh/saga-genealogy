#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/proxy_private_oracle.json: Gramps' `PrivateProxyDb` over the objects of example.gramps.

Two databases: the example database as it is, which has little private data, and a copy where the fixture marks objects and parts of objects private (`marked`): one primary object in eleven of each type, and, in one object in thirteen, one flag in three of its parts (attributes, names, references, addresses, ordinances, URLs…), in the order of their state. The Rust test marks its own database the same way; `edits` lists the objects changed, by type and handle.

For each database and object type, the fixture records the number of objects the proxy shows, their handles, sorted, and the state (`object_to_dict`) of every object the proxy changes; the other objects it shows are as in the database. It also records whether the hidden objects are found by Gramps ID, `has_<type>_handle` of the hidden objects, the number of objects `iter_<type>` gives, `find_backlink_handles` of some hidden objects, and the default person and handle.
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
    ("media", "media"),
    ("repository", "repositories"),
    ("note", "notes"),
]


def mark_parts(state, counter):
    """Set one `private` flag in three of the parts of a state, in the order of the state."""
    if isinstance(state, dict):
        for key, value in state.items():
            if key == "private":
                continue
            mark_parts(value, counter)
        if "private" in state and state is not counter["root"]:
            counter["n"] += 1
            if counter["n"] % 3 == 0:
                state["private"] = True
    elif isinstance(state, list):
        for item in state:
            mark_parts(item, counter)


def mark(db):
    """Mark objects and parts private; the objects changed."""
    from gramps.gen.db import DbTxn  # noqa: PLC0415
    from gramps.gen.lib.json_utils import data_to_object, object_to_dict  # noqa: PLC0415

    edits = []
    for name, _plural in TYPES:
        for index, handle in enumerate(sorted(getattr(db, f"get_{name}_handles")())):
            state = object_to_dict(getattr(db, f"get_{name}_from_handle")(handle))
            original = repr(state)
            if index % 11 == 3:
                state["private"] = True
            if index % 13 == 0:
                mark_parts(state, {"n": 0, "root": state})
            if repr(state) == original:
                continue
            obj = data_to_object(state)
            with DbTxn("mark", db) as trans:
                getattr(db, f"commit_{name}")(obj, trans)
            edits.append([name, handle])
    return edits


def record(base):
    """What the proxy shows of the database."""
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415
    from gramps.gen.proxy import PrivateProxyDb  # noqa: PLC0415

    db = PrivateProxyDb(base)
    data = {}
    for name, plural in TYPES:
        handles = sorted(getattr(db, f"get_{name}_handles")())
        get = getattr(db, f"get_{name}_from_handle")
        get_base = getattr(base, f"get_{name}_from_handle")
        changed = {}
        for handle in handles:
            state = object_to_dict(get(handle))
            if state != object_to_dict(get_base(handle)):
                changed[handle] = state
        shown = set(handles)
        hidden = [h for h in sorted(getattr(base, f"get_{name}_handles")()) if h not in shown]
        data[name] = {
            "count": getattr(db, f"get_number_of_{plural}")(),
            "handles": handles,
            "changed": changed,
            "hidden": hidden,
            "hidden_by_id_is_none": [
                getattr(db, f"get_{name}_from_gramps_id")(get_base(h).gramps_id) is None for h in hidden
            ],
            "has_hidden": [getattr(db, f"has_{name}_handle")(h) for h in hidden],
            "backlinks": {h: sorted(list(x) for x in db.find_backlink_handles(h)) for h in hidden[:5]},
            "iter_count": sum(1 for _ in getattr(db, f"iter_{plural}")()),
        }
    person = db.get_default_person()
    data["default"] = {
        "handle": db.get_default_handle(),
        "person": None if person is None else object_to_dict(person),
    }
    return data


def main():
    db = example_db()
    data = {"example": record(db)}
    edits = mark(db)
    data["edits"] = edits
    data["marked"] = record(db)
    write("proxy_private_oracle.json", data)


if __name__ == "__main__":
    main()
