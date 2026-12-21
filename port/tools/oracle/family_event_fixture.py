#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/family_event_oracle.json from the real Event and Family of gramps/gen/lib.

Builds random events and families through the Gramps setters, with every kind of child object: media references with attributes, attributes, dates, places, citations, notes and tags for events; child references, event references, media references, attributes and LDS ordinances, father and mother for families. Handles come from a small pool so that they repeat. Records for each object: `serialize()` (and `serialize(no_text_date=True)` for events), `json_utils.object_to_dict()`, `get_text_data_list()`, `get_referenced_handles()`, `get_referenced_handles_recursively()`, `matches_string` on a few patterns, `has_handle_reference`, `has_citation_reference`, `has_note_reference` for each class and handle, `is_empty` for events, and a few `remove_handle_references`, `replace_handle_reference` and child citation and note changes. Pairs (the second often a modified copy of the first) record `merge` both ways and, for events, `are_equal`. Also records the schemas and secondary fields. The seed is fixed.

The child object makers come from `names_fixture.py` and `refs_fixture.py`.
"""

import copy
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402
import names_fixture as names  # noqa: E402
import refs_fixture as refs  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "family_event_oracle.json"
lib = gramps_shim.load_lib_package()
json_utils = gramps_shim.load_lib("json_utils")

HANDLES = ["h1", "h2", "h3", ""]
CLASSES = ["Event", "Person", "Place", "Citation", "Media", "Note", "Tag", "Family"]
PATTERNS = ["", "ten", "TEN", "Birth", "birth", "Marriage", "E00", "é", "London", "a", "zz"]
EVENT_CODES = [-1, 0, 1, 7, 12, 13, 25, 40, 46]
FAMILY_CODES = [0, 1, 2, 3, 3, 4]


def handles(rng):
    return [rng.choice(HANDLES) for _ in range(rng.randint(0, 3))]


def opt_handle(rng):
    return rng.choice([None, None, "", "h1", "h2", "h3"])


def primary(rng, obj):
    """What every primary object has: handle, ID, change time, privacy, tags, citations, notes, media and attributes."""
    obj.set_handle(rng.choice([None, "e1", "f1", "x9"]))
    obj.set_gramps_id(rng.choice([None, "E0001", "F0042", "Fé"]))
    obj.set_change_time(rng.choice([0, 0, 1700000000]))
    obj.set_privacy(rng.random() < 0.3)
    for h in handles(rng):
        obj.add_tag(h)
    for h in handles(rng):
        obj.add_citation(h)
    for h in handles(rng):
        obj.add_note(h)
    for _ in range(rng.randint(0, 2)):
        obj.add_media_reference(refs.media_ref(rng))
    for _ in range(rng.randint(0, 2)):
        obj.add_attribute(refs.attribute(rng))


def event(rng):
    e = lib.Event()
    primary(rng, e)
    e.set_date_object(names.random_date(rng))
    e.set_place_handle(rng.choice(["", "", "h1", "h2"]))
    e.set_description(rng.choice(["", "", "ten years", "Birth of Ménard", "London"]))
    e.set_type(names.gramps_type(rng, lib.EventType, EVENT_CODES))
    return e


def child_ref(rng):
    r = names.random_childref(rng)
    r.set_reference_handle(opt_handle(rng))
    return r


def lds_ord(rng):
    o = names.random_ldsord(rng)
    o.set_place_handle(rng.choice(["", "", "h1", "h2"]))
    return o


def family(rng):
    f = lib.Family()
    primary(rng, f)
    f.set_father_handle(opt_handle(rng))
    f.set_mother_handle(opt_handle(rng))
    f.set_relationship(names.gramps_type(rng, lib.FamilyRelType, FAMILY_CODES))
    base = child_ref(rng)
    for _ in range(rng.randint(0, 4)):
        if rng.random() < 0.5:
            item = copy.deepcopy(base)
            item.set_privacy(rng.random() < 0.3)
            item.set_reference_handle(rng.choice(["h1", "h2"]))
        else:
            item = child_ref(rng)
        f.add_child_ref(item)
    for _ in range(rng.randint(0, 3)):
        r = refs.event_ref(rng)
        r.set_reference_handle(rng.choice(["h1", "h2", "h3", None]))
        f.add_event_ref(r)
    for _ in range(rng.randint(0, 2)):
        f.add_lds_ord(lds_ord(rng))
    f.complete = rng.choice([0, 0, 1])
    return f


MAKERS = {"Event": event, "Family": family}


def similar(rng, cls, obj):
    """A copy of `obj` with a few attributes taken from a fresh object, so that merges meet equal and identical children."""
    other = copy.deepcopy(obj)
    fresh = MAKERS[cls](rng)
    fields = ["private", "tag_list", "citation_list", "note_list", "media_list", "attribute_list", "handle", "gramps_id"]
    if cls == "Event":
        fields += ["date", "place", "description", "type"]
    else:
        fields += ["father_handle", "mother_handle", "child_ref_list", "event_ref_list", "lds_ord_list", "type"]
    for _ in range(rng.randint(0, 3)):
        field = rng.choice(fields)
        if field == "type" and cls == "Event":
            other.set_type(fresh.get_type())
        elif field == "description":
            other.set_description(fresh.get_description())
        elif field == "type":
            other.set_relationship(fresh.get_relationship())
        else:
            setattr(other, field, copy.deepcopy(getattr(fresh, field)))
    if rng.random() < 0.3:
        # Children equal to the original's but for privacy or notes.
        for attr in ("media_list", "attribute_list", "child_ref_list", "event_ref_list", "lds_ord_list"):
            for item in getattr(other, attr, []):
                if rng.random() < 0.5:
                    item.set_privacy(not item.get_privacy())
                if rng.random() < 0.3 and hasattr(item, "add_note"):
                    item.add_note(rng.choice(["h1", "h9"]))
    return other


def pairs(lst):
    return [list(t) for t in lst]


# The classes each object handles itself, which the handle operations pick more often.
OWN_CLASSES = {"Event": ["Place"], "Family": ["Event", "Person", "Place"]}


def mutations(rng, cls, obj):
    out = []
    for _ in range(4):
        work = copy.deepcopy(obj)
        op = rng.choice(["remove", "remove", "replace", "replace", "replace_citation", "remove_citation", "replace_note", "remove_note"])
        classname = rng.choice(OWN_CLASSES[cls]) if rng.random() < 0.6 else rng.choice(CLASSES)
        h1, h2, lst = rng.choice(HANDLES), rng.choice(HANDLES), handles(rng)
        if op == "remove" and rng.random() < 0.5:
            lst = rng.choice([["h1"], ["h2"], ["h1", "h2"]])
        if rng.random() < 0.5:
            h1, h2 = rng.choice([("h1", "h2"), ("h2", "h1"), ("h1", "h1")])
        if op == "remove":
            work.remove_handle_references(classname, lst)
        elif op == "replace":
            work.replace_handle_reference(classname, h1, h2)
        elif op == "replace_citation":
            work.replace_citation_references(h1, h2)
        elif op == "remove_citation":
            work.remove_citation_references(lst)
        elif op == "replace_note":
            work.replace_note_references(h1, h2)
        else:
            work.remove_note_references(lst)
        out.append({"op": op, "class": classname, "h1": h1, "h2": h2, "list": lst, "result": work.serialize()})
    return out


def describe(rng, cls, obj):
    record = {
        "class": cls,
        "serialized": obj.serialize(),
        "dict": json_utils.object_to_dict(obj),
        "text": obj.get_text_data_list(),
        "referenced": pairs(obj.get_referenced_handles()),
        "recursive": pairs(obj.get_referenced_handles_recursively()),
        "matches": [[obj.matches_string(p, False), obj.matches_string(p, True)] for p in PATTERNS],
        "has_reference": [[obj.has_handle_reference(c, h) for h in HANDLES] for c in CLASSES],
        "has_citation": [obj.has_citation_reference(h) for h in HANDLES],
        "has_note": [obj.has_note_reference(h) for h in HANDLES],
    }
    if cls == "Event":
        record["no_text_date"] = obj.serialize(no_text_date=True)
        record["is_empty"] = obj.is_empty()
    record["mutations"] = mutations(rng, cls, obj)
    return record


def objects(rng):
    cases = []
    for _ in range(300):
        cls = rng.choice(list(MAKERS))
        cases.append(describe(rng, cls, MAKERS[cls](rng)))
    # Empty and nearly empty events, for is_empty.
    for code in (0, 0, 12):
        e = lib.Event()
        e.set_type(code)
        cases.append(describe(rng, "Event", e))
    return cases


def merges(rng):
    cases = []
    for _ in range(300):
        cls = rng.choice(list(MAKERS))
        a = MAKERS[cls](rng)
        b = similar(rng, cls, a) if rng.random() < 0.8 else MAKERS[cls](rng)
        a_data, b_data = a.serialize(), b.serialize()
        ab = copy.deepcopy(a)
        ab.merge(copy.deepcopy(b))
        ba = copy.deepcopy(b)
        ba.merge(copy.deepcopy(a))
        case = {"class": cls, "a": a_data, "b": b_data, "ab": ab.serialize(), "ba": ba.serialize()}
        if cls == "Event":
            case["are_equal"] = a.are_equal(b)
            case["are_equal_none"] = a.are_equal(None)
        cases.append(json.loads(json.dumps(case)))
    return cases


def main():
    rng = random.Random(20261221)
    data = {
        "objects": objects(rng),
        "merges": merges(rng),
        "schemas": {name: getattr(lib, name).get_schema() for name in MAKERS},
        "secondary_fields": {name: [list(f) for f in getattr(lib, name).get_secondary_fields()] for name in MAKERS},
    }
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{len(data['objects'])} objects, {len(data['merges'])} merges written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
