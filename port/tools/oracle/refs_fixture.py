#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/refs_oracle.json from the real attribute and reference classes of gramps/gen/lib.

Builds random `Attribute`, `SrcAttribute`, `MediaRef`, `EventRef` and `RepoRef` objects through the Gramps setters (types with listed, custom and unlisted codes, child attributes, handles from a small pool so that they repeat, privacy, regions) and records, for each: `serialize`, `object_to_dict`, the text data, the referenced handles, `matches_string` on a few patterns, and the citation and note methods that reach the children. On pairs of similar objects it records `is_equivalent` and `merge`; on lists it records `_merge_attribute_list`, the `MediaBase` and `EventBase` methods (merge, add, has, remove, replace, primary references). It also records the schemas. The seed is fixed.
"""

import copy
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "refs_oracle.json"
lib = gramps_shim.load_lib_package()
json_utils = gramps_shim.load_lib("json_utils")
AttributeBase = gramps_shim.load_lib("attrbase").AttributeBase
SrcAttributeBase = gramps_shim.load_lib("attrbase").SrcAttributeBase
MediaBase = gramps_shim.load_lib("mediabase").MediaBase
EventBase = gramps_shim.load_lib("eventbase").EventBase

HANDLES = ["h1", "h2", "h3", ""]
WORDS = ["", "Ten", "ten years", "Smith", "Ménard", "42"]
PATTERNS = ["", "ten", "TEN", "Ä", "é", "Unknown", "Primary", "Book", "a", "zz"]


def handles(rng):
    return [rng.choice(HANDLES) for _ in range(rng.randint(0, 3))]


def set_type(rng, setter, codes, customs):
    choice = rng.random()
    if choice < 0.6:
        setter(rng.choice(codes))
    elif choice < 0.9:
        setter(rng.choice(customs))
    else:
        setter(rng.choice([77, -5]))


def privacy_notes_citations(rng, obj, citations=True):
    obj.set_privacy(rng.random() < 0.3)
    for h in handles(rng):
        obj.add_note(h)
    if citations:
        for h in handles(rng):
            obj.add_citation(h)


def attribute(rng):
    attr = lib.Attribute()
    privacy_notes_citations(rng, attr)
    set_type(rng, attr.set_type, [-1, 1, 2, 3, 10, 12, 15], ["Height", "Age", "Eye colour"])
    attr.set_value(rng.choice(WORDS))
    return attr


def src_attribute(rng):
    attr = lib.SrcAttribute()
    attr.set_privacy(rng.random() < 0.3)
    set_type(rng, attr.set_type, [-1, 0], ["Height", "Unknown", "Page"])
    attr.set_value(rng.choice(WORDS))
    return attr


def rect(rng):
    if rng.random() < 0.3:
        return None
    return tuple(rng.choice([0, 10, 90]) for _ in range(4))


def media_ref(rng):
    ref = lib.MediaRef()
    privacy_notes_citations(rng, ref)
    ref.set_reference_handle(rng.choice(HANDLES + [None]))
    ref.set_rectangle(rect(rng))
    for _ in range(rng.randint(0, 2)):
        ref.add_attribute(attribute(rng))
    return ref


def event_ref(rng):
    ref = lib.EventRef()
    privacy_notes_citations(rng, ref)
    ref.set_reference_handle(rng.choice(HANDLES + [None]))
    set_type(rng, ref.set_role, [-1, 1, 2, 5, 9], ["Godparent", "Primary"])
    for _ in range(rng.randint(0, 2)):
        ref.add_attribute(attribute(rng))
    return ref


def repo_ref(rng):
    ref = lib.RepoRef()
    privacy_notes_citations(rng, ref, citations=False)
    ref.set_reference_handle(rng.choice(HANDLES + [None]))
    ref.set_call_number(rng.choice(WORDS))
    set_type(rng, ref.set_media_type, [-1, 1, 2, 4, 12], ["Scroll", "Book"])
    return ref


MAKERS = {"Attribute": attribute, "SrcAttribute": src_attribute, "MediaRef": media_ref, "EventRef": event_ref, "RepoRef": repo_ref}


def similar(rng, cls, obj):
    """A copy of `obj` with a few attributes changed, so that pairs are often equal or identical."""
    other = copy.deepcopy(obj)
    fresh = MAKERS[cls](rng)
    for _ in range(rng.randint(0, 2)):
        field = rng.choice(["private", "note_list", "citation_list", "attribute_list", "ref", "rect", "type", "value", "role", "call_number", "media_type"])
        if field == "role" and cls == "EventRef":
            other.set_role(fresh.get_role())
        elif field in ("private", "note_list", "citation_list", "attribute_list", "ref", "rect", "type", "value", "call_number", "media_type") and hasattr(fresh, field):
            setattr(other, field, copy.deepcopy(getattr(fresh, field)))
    return other


def pairs(obj):
    return [list(t) for t in obj]


def describe(cls, obj):
    record = {
        "class": cls,
        "serialized": obj.serialize(),
        "dict": json_utils.object_to_dict(obj),
        "text": obj.get_text_data_list(),
        "referenced": pairs(obj.get_referenced_handles()),
        "recursive": pairs(obj.get_referenced_handles_recursively()),
        "matches": [[obj.matches_string(p, False), obj.matches_string(p, True)] for p in PATTERNS],
    }
    if cls in ("MediaRef", "EventRef", "Attribute"):
        record["has_citation"] = [obj.has_citation_reference(h) for h in HANDLES]
    if cls != "SrcAttribute":
        record["has_note"] = [obj.has_note_reference(h) for h in HANDLES]
    return record


def mutations(rng, cls, obj):
    """Citation and note methods that reach the children."""
    out = []
    for _ in range(2):
        work = copy.deepcopy(obj)
        op = rng.choice(["replace_citation", "remove_citation", "replace_note", "remove_note", "remove_note_refs"])
        if cls == "RepoRef" and "citation" in op:
            op = "replace_note"
        h1, h2, lst = rng.choice(HANDLES), rng.choice(HANDLES), handles(rng)
        if op == "replace_citation":
            work.replace_citation_references(h1, h2)
        elif op == "remove_citation":
            work.remove_citation_references(lst)
        elif op == "replace_note":
            work.replace_note_references(h1, h2)
        elif op == "remove_note":
            work.remove_note(h1)
        else:
            work.remove_note_references(lst)
        out.append({"op": op, "h1": h1, "h2": h2, "list": lst, "result": work.serialize()})
    return out


def objects(rng):
    cases = []
    for _ in range(600):
        cls = rng.choice(list(MAKERS))
        obj = MAKERS[cls](rng)
        record = describe(cls, obj)
        if cls != "SrcAttribute":
            record["mutations"] = mutations(rng, cls, obj)
        cases.append(record)
    return cases


def merges(rng):
    cases = []
    for _ in range(600):
        cls = rng.choice(list(MAKERS))
        a = MAKERS[cls](rng)
        b = similar(rng, cls, a) if rng.random() < 0.8 else MAKERS[cls](rng)
        merged = copy.deepcopy(a)
        merged.merge(copy.deepcopy(b))
        cases.append({"class": cls, "a": a.serialize(), "b": b.serialize(), "equivalent": a.is_equivalent(b), "is_equal": a.is_equal(b), "merged": merged.serialize()})
    return cases


def ref_list(rng, maker, n):
    items = []
    for _ in range(n):
        if items and rng.random() < 0.5:
            items.append(similar(rng, maker.__name__ == "media_ref" and "MediaRef" or "EventRef", rng.choice(items)))
        else:
            items.append(maker(rng))
    return items


def bases(rng):
    cases = []
    for _ in range(400):
        kind = rng.choice(["attribute", "src_attribute", "media", "event"])
        if kind in ("attribute", "src_attribute"):
            maker, holder_cls, cls = (attribute, AttributeBase, "Attribute") if kind == "attribute" else (src_attribute, SrcAttributeBase, "SrcAttribute")
            mine = [maker(rng) for _ in range(rng.randint(0, 3))]
            theirs = [similar(rng, cls, rng.choice(mine)) if mine and rng.random() < 0.6 else maker(rng) for _ in range(rng.randint(0, 3))]
            holder, other = holder_cls(), holder_cls()
            for attr in mine:
                holder.add_attribute(copy.deepcopy(attr))
            for attr in theirs:
                other.add_attribute(copy.deepcopy(attr))
            holder._merge_attribute_list(other)
            cases.append({"kind": kind, "op": "merge", "start": [a.serialize() for a in mine], "other": [a.serialize() for a in theirs], "end": holder.serialize()})
            continue
        maker = media_ref if kind == "media" else event_ref
        holder, other = (MediaBase(), MediaBase()) if kind == "media" else (EventBase(), EventBase())
        mine = ref_list(rng, maker, rng.randint(0, 5))
        theirs = ref_list(rng, maker, rng.randint(0, 3))
        if kind == "media":
            holder.media_list = copy.deepcopy(mine)
            other.media_list = copy.deepcopy(theirs)
        else:
            holder.event_ref_list = copy.deepcopy(mine)
            other.event_ref_list = copy.deepcopy(theirs)
        ops = ["has", "remove", "replace", "replace", "replace"] + (["merge", "add"] if kind == "media" else ["add", "primary"])
        op = rng.choice(ops)
        h1, h2, lst = rng.choice(HANDLES), rng.choice(HANDLES), handles(rng)
        role = None
        result = None
        if op == "has":
            result = holder.has_media_reference(h1) if kind == "media" else holder._has_event_reference(h1)
        elif op == "remove":
            (holder.remove_media_references if kind == "media" else holder._remove_event_references)(lst)
        elif op == "replace":
            (holder.replace_media_references if kind == "media" else holder._replace_event_references)(h1, h2)
        elif op == "merge":
            holder._merge_media_list(other)
        elif op == "add":
            for item in copy.deepcopy(theirs):
                (holder.add_media_reference if kind == "media" else holder.add_event_ref)(item)
        elif op == "primary":
            role = rng.choice([[1, ""], [5, ""], [0, "Godparent"], [0, "Primary"]])
            role_obj = lib.EventRoleType()
            role_obj.unserialize(tuple(role))
            result = [r.serialize() for r in holder.get_primary_event_ref_list(role_obj)]
        cases.append({"kind": kind, "op": op, "h1": h1, "h2": h2, "list": lst, "role": role, "start": [r.serialize() for r in mine], "other": [r.serialize() for r in theirs], "result": result, "end": holder.serialize()})
    return cases


def replaces(rng):
    """Replacements in longer lists of two handles, where references to the old handle sit before and after the one to the new handle, often equal to it."""
    cases = []
    for _ in range(300):
        kind = rng.choice(["media", "event"])
        cls, maker = ("MediaRef", media_ref) if kind == "media" else ("EventRef", event_ref)
        base = maker(rng)
        items = []
        for _ in range(rng.randint(3, 7)):
            item = similar(rng, cls, base) if rng.random() < 0.7 else maker(rng)
            item.set_reference_handle(rng.choice(["h1", "h2"]))
            items.append(item)
        holder = MediaBase() if kind == "media" else EventBase()
        h1, h2 = rng.choice([("h1", "h2"), ("h2", "h1"), ("h1", "h1")])
        if kind == "media":
            holder.media_list = copy.deepcopy(items)
            holder.replace_media_references(h1, h2)
        else:
            holder.event_ref_list = copy.deepcopy(items)
            holder._replace_event_references(h1, h2)
        cases.append({"kind": kind, "op": "replace", "h1": h1, "h2": h2, "list": [], "role": None, "start": [r.serialize() for r in items], "other": [], "result": None, "end": holder.serialize()})
    return cases


def main():
    rng = random.Random(20261221)
    data = {
        "objects": objects(rng),
        "merges": merges(rng),
        "bases": bases(rng) + replaces(rng),
        "schemas": {name: getattr(lib, name).get_schema() for name in MAKERS},
    }
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{len(data['objects'])} objects, {len(data['merges'])} merges, {len(data['bases'])} list cases written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
