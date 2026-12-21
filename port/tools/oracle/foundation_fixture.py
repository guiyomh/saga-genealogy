#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/foundation_oracle.json: what the base classes of gramps/gen/lib do on objects of every primary class.

Uses the random object generators of the other fixture scripts (persons, families, events, places, repositories, sources, citations, media, notes) and records, for each object: `BaseObject.matches_regexp` on patterns that Python `re` and the Rust `regex` crate read alike, case sensitive and not; `create(serialize())`, serialized again; and the `PrimaryObject` dispatch: `has_handle_reference` for every class and handle of a small pool, and the state after `remove_handle_references` and `replace_handle_reference` for each class. The seed is fixed.
"""

import copy
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402
import family_event_fixture  # noqa: E402
import notes_fixture  # noqa: E402
import person_fixture  # noqa: E402
import place_repo_fixture  # noqa: E402
import sources_fixture  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "foundation_oracle.json"
lib = gramps_shim.load_lib_package()
ju = gramps_shim.load_lib("json_utils")

GENERATORS = {
    "Person": person_fixture.person,
    "Family": family_event_fixture.family,
    "Event": family_event_fixture.event,
    "Place": place_repo_fixture.place,
    "Repository": place_repo_fixture.repository,
    "Source": sources_fixture.source,
    "Citation": sources_fixture.citation,
    "Media": sources_fixture.media,
    "Note": notes_fixture.note,
}
PATTERNS = ["", "a", "I0", "I00[0-9]", ".*an", "[A-Z][a-z]+", "(Wim|Jan|Amsterdam)", r"\w+ \w+", "é", r"\d\d", "x|y", "ST"]
CLASSES = ["Person", "Family", "Event", "Place", "Citation", "Source", "Repository", "Media", "Note", "Tag"]


def json_copy(value):
    return json.loads(json.dumps(value))


def guard(function):
    try:
        return function()
    except Exception as err:  # noqa: BLE001
        return {"exception": type(err).__name__}


def record(rng, cls, obj):
    handles = sorted({h for _, h in obj.get_referenced_handles_recursively() if isinstance(h, str)} | {"zz", ""})
    rec = {
        "class": cls,
        "state": json_copy(ju.object_to_dict(obj)),
        "regexp": [[p, cs, obj.matches_regexp(p, cs)] for p in PATTERNS for cs in (False, True)],
        "create": json_copy(type(obj).create(obj.serialize()).serialize()),
        "has": [[c, h, guard(lambda c=c, h=h: bool(obj.has_handle_reference(c, h)))] for c in CLASSES for h in handles],
        "remove": [],
        "replace": [],
    }
    for c in CLASSES:
        victims = rng.sample(handles, min(len(handles), rng.randint(1, 2)))
        other = copy.deepcopy(obj)
        try:
            other.remove_handle_references(c, victims)
            rec["remove"].append([c, victims, json_copy(other.serialize())])
        except Exception as err:  # noqa: BLE001
            rec["remove"].append([c, victims, {"exception": type(err).__name__}])
        old, new = rng.choice(handles), rng.choice(handles + ["n1"])
        if old == new or old == "":
            # Gramps loops forever on some classes there; the object ports record that case themselves.
            continue
        other = copy.deepcopy(obj)
        try:
            other.replace_handle_reference(c, old, new)
            rec["replace"].append([c, old, new, json_copy(other.serialize())])
        except Exception as err:  # noqa: BLE001
            rec["replace"].append([c, old, new, {"exception": type(err).__name__}])
    return rec


def main():
    rng = random.Random(20261224)
    cases = []
    for cls, make in GENERATORS.items():
        for _ in range(15):
            cases.append(record(rng, cls, make(rng)))
    OUT.write_text(json.dumps({"cases": cases}, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    exceptions = sum(1 for c in cases for r in c["has"] + c["remove"] + c["replace"] if isinstance(r[-1], dict))
    print(f"{len(cases)} objects ({exceptions} Gramps exceptions) written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
