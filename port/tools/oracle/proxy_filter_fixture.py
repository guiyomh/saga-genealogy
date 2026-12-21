#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/proxy_filter_oracle.json: Gramps' `FilterProxyDb` on example.gramps.

For each case (no filter, a person filter, the three filters, and a proxy over another), records for every table the number of objects, the sorted handles the proxy lists (or those of the base database it hides, whichever list is shorter), whether it iterates the same handles and objects; the serialized objects of a sample of shown handles and of some hidden ones (`None`), by handle and by Gramps ID (where `FilterProxyDb` raises the `AttributeError` of a method Gramps' databases do not have); the home person and the initial person. Gramps' rules give the filters: `IsAncestorOf` for people, `HasType` for events, `RegExpIdOf` for notes.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import TABLES, example_db, write  # noqa: E402

PLURAL = {"Person": "people", "Family": "families", "Event": "events", "Place": "places", "Source": "sources", "Citation": "citations", "Media": "media", "Repository": "repositories", "Note": "notes", "Tag": "tags"}
SAMPLE = 9
HIDDEN = 3


def data(obj):
    """The serialized object, as JSON gives it, or `None`."""
    return None if obj is None else json.loads(json.dumps(obj.serialize()))


def filters():
    """The person, event and note filters of the cases."""
    from gramps.gen.filters import GenericFilterFactory, rules  # noqa: PLC0415

    person = GenericFilterFactory("Person")()
    person.add_rule(rules.person.IsAncestorOf(["I0044", "1"]))
    event = GenericFilterFactory("Event")()
    event.add_rule(rules.event.HasType(["Birth"]))
    note = GenericFilterFactory("Note")()
    note.add_rule(rules.note.RegExpIdOf(["N000[0-4]"], use_regex=True))
    return person, event, note


def table(proxy, base, name):
    """What the proxy shows of a table."""
    handles = sorted(proxy.method("get_%s_handles", name)())
    shown = set(handles)
    base_handles = sorted(base.method("get_%s_handles", name)())
    hidden = [h for h in base_handles if h not in shown][:HIDDEN]
    step = max(1, len(handles) // SAMPLE)
    sample = handles[::step][:SAMPLE] + hidden
    get = proxy.method("get_%s_from_handle", name)
    entries = []
    for handle in sample:
        entry = {"handle": handle, "has": proxy.method("has_%s_handle", name)(handle), "data": data(get(handle))}
        if name != "Tag":
            gid = base.method("get_%s_from_handle", name)(handle).gramps_id
            entry["gramps_id"] = gid
            try:
                entry["by_id"] = data(proxy.method("get_%s_from_gramps_id", name)(gid))
            except AttributeError as err:
                # `FilterProxyDb` calls `get_raw_<type>_from_id_data`, which Gramps' databases do not have.
                entry["by_id"] = {"error": type(err).__name__}
        entries.append(entry)
    shown_list = handles if len(handles) <= len(base_handles) - len(handles) else None
    return {
        "count": getattr(proxy, "get_number_of_" + PLURAL[name])(),
        "shown": shown_list,
        "hidden": None if shown_list is not None else [h for h in base_handles if h not in shown],
        "iter_handles_same": sorted(proxy.method("iter_%s_handles", name)()) == handles,
        "iter_objects_same": sorted(obj.handle for obj in getattr(proxy, "iter_" + PLURAL[name])()) == handles,
        "sample": entries,
    }


def case(proxy, base):
    """What a proxy shows."""
    default = proxy.get_default_person()
    initial = proxy.find_initial_person()
    return {
        "tables": {name: table(proxy, base, name) for name in TABLES},
        "default_handle": proxy.get_default_handle(),
        "default_person": None if default is None else default.handle,
        "initial_person": None if initial is None else initial.handle,
    }


def main():
    db = example_db()
    from gramps.gen.proxy import FilterProxyDb  # noqa: PLC0415

    person, event, note = filters()
    cases = {
        "none": case(FilterProxyDb(db), db),
        "person": case(FilterProxyDb(db, person_filter=person), db),
        "all": case(FilterProxyDb(db, person_filter=person, event_filter=event, note_filter=note), db),
        "chained": case(FilterProxyDb(FilterProxyDb(db, person_filter=person), event_filter=event, note_filter=note), db),
    }
    write("proxy_filter_oracle.json", cases)


if __name__ == "__main__":
    main()
