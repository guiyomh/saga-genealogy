#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/sources_oracle.json from the real `Source`, `Citation` and `Media` classes of gramps/gen/lib.

Builds random objects through the Gramps setters, with every kind of child object they hold (media references with attributes, repository references, source attributes, attributes with citations and notes), dates, handles from a small pool so that they repeat, tags, privacy, IDs and change times. Records for each: `serialize` (and `serialize(no_text_date=True)`), `object_to_dict`, the text data, the referenced handles, `matches_string`, the `PrimaryObject` handle reference methods for each class name, and the note, citation and repository methods that reach the children. On pairs of similar objects it records `merge`. It also records `Media.set_path` on tricky paths, the schemas and the secondary fields. The seed is fixed.
"""

import copy
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "sources_oracle.json"
lib = gramps_shim.load_lib_package()
json_utils = gramps_shim.load_lib("json_utils")
Date = lib.Date

HANDLES = ["h1", "h2", "h3", ""]
WORDS = ["", "Ten", "ten years", "Smith", "Ménard", "42", "p. 10", "Census 1851"]
PATTERNS = ["", "ten", "TEN", "Ä", "é", "census", "Unknown", "Book", "a", "zz", "S1", "png"]
CLASSNAMES = ["Citation", "Media", "Note", "Source", "Repository", "Tag", "Person"]
PATHS = [
    "", ".", "a/../b//c.png", "/home/x/./y.jpg", "//srv/share/../f.png", "///a/../..", "../a/..",
    "http://example.com/../a.png", "HTTPS://x/./y", "file:///a/../b", "file:a/./b", "  file:x/../y",
    "C:\\photos\\..\\a.png", "1a:b/../c", "a_b:c/../d", "ht\ttp://x/../y", "mailto:x/../y", "photo.png",
    "./photo.png", "a//b/", "\x01http:a/../b",
]


def handles(rng):
    return [rng.choice(HANDLES) for _ in range(rng.randint(0, 3))]


def random_type(rng, setter, codes, customs):
    choice = rng.random()
    if choice < 0.6:
        setter(rng.choice(codes))
    elif choice < 0.9:
        setter(rng.choice(customs))
    else:
        setter(rng.choice([77, -5]))


def random_date(rng):
    d = Date()
    r = rng.random()
    if r < 0.4:
        return d
    if r < 0.8:
        d.set_yr_mon_day(rng.choice([1789, 1820, 1999]), rng.randint(0, 12), rng.randint(0, 28))
        if rng.random() < 0.3:
            d.set_quality(rng.choice([Date.QUAL_ESTIMATED, Date.QUAL_CALCULATED]))
        if rng.random() < 0.2:
            d.set_modifier(Date.MOD_ABOUT)
        return d
    d.set_text_value(rng.choice(["sometime", "", "1789?"]))
    return d


def attribute(rng):
    attr = lib.Attribute()
    attr.set_privacy(rng.random() < 0.3)
    for h in handles(rng):
        attr.add_note(h)
    for h in handles(rng):
        attr.add_citation(h)
    random_type(rng, attr.set_type, [-1, 1, 2, 3, 10, 12], ["Height", "Age"])
    attr.set_value(rng.choice(WORDS))
    return attr


def src_attribute(rng):
    attr = lib.SrcAttribute()
    attr.set_privacy(rng.random() < 0.3)
    random_type(rng, attr.set_type, [-1, 0], ["Height", "Unknown", "Page"])
    attr.set_value(rng.choice(WORDS))
    return attr


def media_ref(rng):
    ref = lib.MediaRef()
    ref.set_privacy(rng.random() < 0.3)
    for h in handles(rng):
        ref.add_note(h)
    for h in handles(rng):
        ref.add_citation(h)
    ref.set_reference_handle(rng.choice(HANDLES + [None]))
    ref.set_rectangle(None if rng.random() < 0.4 else tuple(rng.choice([0, 10, 90]) for _ in range(4)))
    for _ in range(rng.randint(0, 2)):
        ref.add_attribute(attribute(rng))
    return ref


def repo_ref(rng):
    ref = lib.RepoRef()
    ref.set_privacy(rng.random() < 0.3)
    for h in handles(rng):
        ref.add_note(h)
    ref.set_reference_handle(rng.choice(HANDLES + [None]))
    ref.set_call_number(rng.choice(WORDS))
    random_type(rng, ref.set_media_type, [-1, 1, 2, 4, 12], ["Scroll", "Book"])
    return ref


def primary(rng, obj):
    obj.set_handle(rng.choice(["S1", "C1", "M1", None]))
    obj.set_gramps_id(rng.choice(["S0001", "C0042", "M0003", ""]))
    obj.set_change_time(rng.choice([0, 1700000000, 86399]))
    obj.set_privacy(rng.random() < 0.3)
    for h in handles(rng):
        obj.add_tag(h)
    for h in handles(rng):
        obj.add_note(h)


def source(rng):
    src = lib.Source()
    primary(rng, src)
    src.set_title(rng.choice(WORDS))
    src.set_author(rng.choice(WORDS))
    src.set_publication_info(rng.choice(WORDS))
    src.set_abbreviation(rng.choice(WORDS))
    for _ in range(rng.randint(0, 2)):
        src.add_media_reference(media_ref(rng))
    for _ in range(rng.randint(0, 2)):
        src.add_attribute(src_attribute(rng))
    for _ in range(rng.randint(0, 3)):
        src.add_repo_reference(repo_ref(rng))
    return src


def citation(rng):
    cit = lib.Citation()
    primary(rng, cit)
    cit.set_date_object(random_date(rng))
    cit.set_page(rng.choice(WORDS))
    cit.set_confidence_level(rng.randint(0, 4))
    cit.set_reference_handle(rng.choice(HANDLES + [None]))
    for _ in range(rng.randint(0, 2)):
        cit.add_media_reference(media_ref(rng))
    for _ in range(rng.randint(0, 2)):
        cit.add_attribute(src_attribute(rng))
    return cit


def media(rng):
    med = lib.Media()
    primary(rng, med)
    med.set_date_object(random_date(rng))
    med.set_path(rng.choice(PATHS))
    med.set_mime_type(rng.choice(["", "image/png", "application/pdf"]))
    med.set_description(rng.choice(WORDS))
    med.set_checksum(rng.choice(["", "d41d8cd98f00b204e9800998ecf8427e"]))
    for h in handles(rng):
        med.add_citation(h)
    for _ in range(rng.randint(0, 3)):
        med.add_attribute(attribute(rng))
    return med


MAKERS = {"Source": source, "Citation": citation, "Media": media}
FIELDS = ["private", "note_list", "tag_list", "media_list", "attribute_list", "reporef_list", "citation_list", "confidence", "page", "title", "date", "path", "source_handle"]


def similar(rng, cls, obj):
    """A copy of `obj` with a few attributes changed, and child lists often sharing similar items."""
    other = copy.deepcopy(obj)
    fresh = MAKERS[cls](rng)
    for _ in range(rng.randint(0, 3)):
        field = rng.choice(FIELDS)
        if not hasattr(fresh, field):
            continue
        value = copy.deepcopy(getattr(fresh, field))
        mine = getattr(other, field)
        if isinstance(value, list) and mine and rng.random() < 0.5:
            # Keep some of our items, perhaps changed, so that the merge finds equal and identical ones.
            value = value + [copy.deepcopy(rng.choice(mine))]
            if field == "reporef_list":
                value[-1].set_privacy(not value[-1].get_privacy())
        setattr(other, field, value)
    return other


def pairs(lst):
    return [list(t) for t in lst]


def try_call(fn):
    try:
        return fn()
    except Exception as err:  # noqa: BLE001
        return {"error": type(err).__name__}


def describe(cls, obj):
    record = {
        "class": cls,
        "serialized": obj.serialize(),
        "dict": json_utils.object_to_dict(obj),
        "text": obj.get_text_data_list(),
        "referenced": pairs(obj.get_referenced_handles()),
        "recursive": pairs(obj.get_referenced_handles_recursively()),
        "matches": [[obj.matches_string(p, False), obj.matches_string(p, True)] for p in PATTERNS],
        "has_handle": [[try_call(lambda c=c, h=h: obj.has_handle_reference(c, h)) for h in HANDLES] for c in CLASSNAMES],
        "has_note": [obj.has_note_reference(h) for h in HANDLES],
        "has_citation": [obj.has_citation_reference(h) for h in HANDLES],
    }
    if cls in ("Citation", "Media"):
        record["serialized_no_text"] = obj.serialize(True)
    if cls in ("Source", "Citation"):
        record["has_media"] = [obj.has_media_reference(h) for h in HANDLES]
    if cls == "Source":
        record["has_repo"] = [obj.has_repo_reference(h) for h in HANDLES]
    return record


def mutations(rng, cls, obj):
    out = []
    ops = ["remove_handle", "replace_handle", "replace_note", "remove_note", "remove_note_refs", "replace_citation", "remove_citation", "replace_tag"]
    if cls != "Media":
        ops += ["replace_media", "remove_media"]
    if cls == "Source":
        ops += ["replace_repo", "replace_repo", "remove_repo"]
    for _ in range(5):
        work = copy.deepcopy(obj)
        op = rng.choice(ops)
        # Half the time, a class the object refers to itself: repositories, its source, notes, media, citations.
        own = {"Source": ["Repository", "Note", "Media"], "Citation": ["Source", "Note", "Media"], "Media": ["Citation", "Note"]}[cls]
        classname = rng.choice(own) if rng.random() < 0.5 else rng.choice(CLASSNAMES)
        h1, h2, lst = rng.choice(HANDLES), rng.choice(HANDLES), handles(rng)
        if op == "remove_handle":
            work.remove_handle_references(classname, lst)
        elif op == "replace_handle":
            if classname == "Repository" and h1 == "":
                h1 = "h1"  # Gramps loops forever on an empty old handle.
            work.replace_handle_reference(classname, h1, h2)
        elif op == "replace_note":
            work.replace_note_references(h1, h2)
        elif op == "remove_note":
            work.remove_note(h1)
        elif op == "remove_note_refs":
            work.remove_note_references(lst)
        elif op == "replace_citation":
            work.replace_citation_references(h1, h2)
        elif op == "remove_citation":
            work.remove_citation_references(lst)
        elif op == "replace_tag":
            work.replace_tag_references(h1, h2)
        elif op == "replace_media":
            work.replace_media_references(h1, h2)
        elif op == "remove_media":
            work.remove_media_references(lst)
        elif op == "replace_repo":
            work.replace_repo_references(h1, h2)
        else:
            work.remove_repo_references(lst)
        out.append({"op": op, "classname": classname, "h1": h1, "h2": h2, "list": lst, "result": work.serialize()})
    return out


def objects(rng):
    cases = []
    for _ in range(400):
        cls = rng.choice(list(MAKERS))
        obj = MAKERS[cls](rng)
        record = describe(cls, obj)
        record["mutations"] = mutations(rng, cls, obj)
        cases.append(record)
    return cases


def merges(rng):
    cases = []
    for _ in range(400):
        cls = rng.choice(list(MAKERS))
        a = MAKERS[cls](rng)
        b = similar(rng, cls, a) if rng.random() < 0.8 else MAKERS[cls](rng)
        a_data, b_data = json.loads(json.dumps(a.serialize())), json.loads(json.dumps(b.serialize()))
        merged = copy.deepcopy(a)
        merged.merge(copy.deepcopy(b))
        cases.append({"class": cls, "a": a_data, "b": b_data, "merged": merged.serialize()})
    return cases


def repo_replaces(rng):
    """`replace_repo_references` on longer lists of two handles, where references to the old handle sit before and after one to the new handle, often equal to it."""
    cases = []
    for _ in range(200):
        src = lib.Source()
        base = repo_ref(rng)
        for _ in range(rng.randint(3, 7)):
            item = copy.deepcopy(base) if rng.random() < 0.6 else repo_ref(rng)
            if rng.random() < 0.3:
                item.set_privacy(not item.get_privacy())
            item.set_reference_handle(rng.choice(["h1", "h2"]))
            src.add_repo_reference(item)
        h1, h2 = rng.choice([("h1", "h2"), ("h2", "h1"), ("h1", "h1")])
        start = json.loads(json.dumps(src.serialize()))
        src.replace_repo_references(h1, h2)
        cases.append({"start": start, "h1": h1, "h2": h2, "end": src.serialize()})
    return cases


def paths():
    out = []
    for path in PATHS:
        med = lib.Media()
        med.set_path(path)
        out.append([path, med.get_path()])
    return out


def main():
    rng = random.Random(20261221)
    data = {
        "objects": objects(rng),
        "merges": merges(rng),
        "repo_replaces": repo_replaces(rng),
        "paths": paths(),
        "schemas": {name: getattr(lib, name).get_schema() for name in MAKERS},
        "secondary_fields": {name: [list(f) for f in getattr(lib, name).get_secondary_fields()] for name in MAKERS},
    }
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{len(data['objects'])} objects, {len(data['merges'])} merges, {len(data['repo_replaces'])} replacements written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
