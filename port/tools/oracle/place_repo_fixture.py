#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/place_repo_oracle.json from the real Place and Repository of gramps/gen/lib.

Builds random places (with names and alternative names, enclosing place references, alternate locations, media references with attributes, urls, citations, notes, tags, types with custom and unlisted codes) and random repositories (with addresses, urls, notes, tags, types) through the Gramps setters, and records for each: serialize, json_utils.object_to_dict, get_text_data_list, get_referenced_handles_recursively, matches_string on a few patterns, has_handle_reference, remove_handle_references and replace_handle_reference for each class of reference, the citation and note mixin methods, get_all_names for places, and merge with a variation of the object. Also the objects that a new Place() and Repository() give, the schemas and the secondary fields. The seed is fixed.
"""

import copy
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "place_repo_oracle.json"
lib = gramps_shim.load_lib_package()
json_utils = gramps_shim.load_lib("json_utils")
Date = lib.Date

HANDLES = ["h1", "h2", "h3"]
WORDS = ["", "", "Amsterdam", "amsterdam", "Leiden", "Évreux", "ß", "52.37", "4.89", "N52°22'", "NL-NH"]
NAMES = ["", "Amsterdam", "Rotterdam", "Leiden", "Mokum"]
PATTERNS = [("am", False), ("AM", True), ("Am", True), ("city", False), ("Library", True), ("", False), ("ß", False), ("x", False), ("52", False)]
CLASSES = ["Citation", "Media", "Note", "Place", "Tag", "Repository"]


def handles(rng):
    return [rng.choice(HANDLES) for _ in range(rng.randint(0, 3))]


def rand_date(rng):
    kind = rng.choice(["empty", "empty", "empty", "ymd", "about", "text"])
    date = Date()
    if kind == "ymd":
        date.set_yr_mon_day(rng.choice([1800, 1900]), rng.choice([0, 5]), rng.choice([0, 5]))
    elif kind == "about":
        date.set(Date.QUAL_NONE, Date.MOD_ABOUT, Date.CAL_GREGORIAN, (5, 12, 1999, False))
    elif kind == "text":
        date.set(Date.QUAL_NONE, Date.MOD_TEXTONLY, Date.CAL_GREGORIAN, Date.EMPTY, text="circa")
    return date


def set_type(rng, setter, codes, customs):
    choice = rng.random()
    if choice < 0.6:
        setter(rng.choice(codes))
    elif choice < 0.9:
        setter(rng.choice(customs))
    else:
        setter(rng.choice([77, -5]))


def place_name(rng):
    name = lib.PlaceName(value=rng.choice(NAMES), lang=rng.choice(["", "", "nl"]))
    name.set_date_object(rand_date(rng))
    return name


def place_ref(rng):
    ref = lib.PlaceRef()
    ref.set_reference_handle(rng.choice(HANDLES + [None]))
    ref.set_date_object(rand_date(rng))
    return ref


def location(rng):
    loc = lib.Location()
    for setter in ("set_street", "set_locality", "set_city", "set_county", "set_state", "set_country", "set_postal_code", "set_phone", "set_parish"):
        getattr(loc, setter)(rng.choice(WORDS) if rng.random() < 0.4 else "")
    return loc


def url(rng):
    u = lib.Url()
    u.set_path(rng.choice(["http://example.com", "example.org", "mailto:a@b.nl"]))
    u.set_description(rng.choice(WORDS))
    u.set_type(rng.choice([-1, 0, 1, 2, 3, 4, "Blog"]) if rng.random() < 0.9 else 7)
    u.set_privacy(rng.random() < 0.3)
    return u


def attribute(rng):
    attr = lib.Attribute()
    attr.set_privacy(rng.random() < 0.3)
    for h in handles(rng):
        attr.add_note(h)
    for h in handles(rng):
        attr.add_citation(h)
    set_type(rng, attr.set_type, [-1, 1, 12], ["Height", "Age"])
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
    ref.set_rectangle(None if rng.random() < 0.5 else (0, 10, 90, 90))
    for _ in range(rng.randint(0, 2)):
        ref.add_attribute(attribute(rng))
    return ref


def address(rng):
    addr = lib.Address()
    addr.set_city(rng.choice(WORDS))
    addr.set_street(rng.choice(WORDS))
    addr.set_privacy(rng.random() < 0.3)
    addr.set_date_object(rand_date(rng))
    for h in handles(rng):
        addr.add_citation(h)
    for h in handles(rng):
        addr.add_note(h)
    return addr


def primary(rng, obj):
    obj.set_handle(rng.choice([None, "p1", "p2"]))
    obj.set_gramps_id(rng.choice([None, "P0001", "R0001", "am-1"]))
    obj.set_change_time(rng.choice([0, 1734567890]))
    obj.set_privacy(rng.random() < 0.3)
    for h in handles(rng):
        obj.add_tag(h)
    for h in handles(rng):
        obj.add_note(h)


def place(rng):
    p = lib.Place()
    primary(rng, p)
    for h in handles(rng):
        p.add_citation(h)
    p.set_title(rng.choice(WORDS))
    p.set_longitude(rng.choice(WORDS))
    p.set_latitude(rng.choice(WORDS))
    p.set_code(rng.choice(WORDS))
    set_type(rng, p.set_type, [-1, 1, 4, 16, 20], ["City", "Hamlet", "Polder"])
    p.set_name(place_name(rng))
    for _ in range(rng.randint(0, 3)):
        p.add_alternative_name(place_name(rng))
    for _ in range(rng.randint(0, 3)):
        p.add_placeref(place_ref(rng))
    for _ in range(rng.randint(0, 2)):
        p.add_alternate_locations(location(rng))
    for _ in range(rng.randint(0, 2)):
        p.add_media_reference(media_ref(rng))
    for _ in range(rng.randint(0, 2)):
        p.add_url(url(rng))
    return p


def repository(rng):
    r = lib.Repository()
    primary(rng, r)
    r.set_name(rng.choice(WORDS))
    set_type(rng, r.set_type, [-1, 1, 4, 6], ["Library", "Abbey"])
    for _ in range(rng.randint(0, 3)):
        r.add_address(address(rng))
    for _ in range(rng.randint(0, 2)):
        r.add_url(url(rng))
    return r


def pick(rng, items, maker):
    """A copy of one of the items, or a new object."""
    if items and rng.random() < 0.6:
        return copy.deepcopy(rng.choice(items))
    return maker(rng)


def vary(rng, cls, obj):
    """Another object of the class that shares some children with obj, so that merges find identical and equal ones."""
    other = place(rng) if cls == "Place" else repository(rng)
    if rng.random() < 0.3:
        other.set_privacy(not obj.get_privacy())
    other.set_tag_list([rng.choice(HANDLES) for _ in range(rng.randint(0, 3))])
    other.set_note_list([rng.choice(HANDLES) for _ in range(rng.randint(0, 3))])
    other.set_url_list([pick(rng, obj.get_url_list(), url) for _ in range(rng.randint(0, 3))])
    if cls == "Place":
        other.set_citation_list([rng.choice(HANDLES) for _ in range(rng.randint(0, 3))])
        names = obj.get_all_names()
        if rng.random() < 0.5:
            other.set_name(pick(rng, names, place_name))
        alt = [pick(rng, names, place_name) for _ in range(rng.randint(0, 4))]
        if rng.random() < 0.2:
            alt.append(lib.PlaceName())
        other.set_alternative_names(alt)
        other.set_placeref_list([pick(rng, obj.get_placeref_list(), place_ref) for _ in range(rng.randint(0, 3))])
        other.set_alternate_locations([pick(rng, obj.get_alternate_locations(), location) for _ in range(rng.randint(0, 3))])
        media = []
        for _ in range(rng.randint(0, 3)):
            m = pick(rng, obj.get_media_list(), media_ref)
            if rng.random() < 0.3:
                m.set_privacy(not m.get_privacy())
            media.append(m)
        other.set_media_list(media)
    else:
        addresses = []
        for _ in range(rng.randint(0, 3)):
            a = pick(rng, obj.get_address_list(), address)
            if rng.random() < 0.3:
                a.set_privacy(not a.get_privacy())
            addresses.append(a)
        other.set_address_list(addresses)
    return other


def snap(value):
    return json.loads(json.dumps(value))


def record(rng, cls, obj):
    rec = {
        "serialize": obj.serialize(),
        "dict": json_utils.object_to_dict(obj),
        "text_data": obj.get_text_data_list(),
        "referenced": [list(t) for t in obj.get_referenced_handles_recursively()],
        "matches": [[p, c, obj.matches_string(p, c)] for p, c in PATTERNS],
        "has": [[c, h, obj.has_handle_reference(c, h)] for c in CLASSES for h in HANDLES],
        "citation": {
            "has": [[h, obj.has_citation_reference(h)] for h in HANDLES],
            "list": list(obj.get_citation_list()),
        },
        "note_has": [[h, obj.has_note_reference(h)] for h in HANDLES],
    }
    rec = snap(rec)
    removes = []
    for c in CLASSES:
        hs = [rng.choice(HANDLES) for _ in range(rng.randint(1, 2))]
        o = copy.deepcopy(obj)
        o.remove_handle_references(c, hs)
        removes.append(snap([c, hs, o.serialize()]))
    rec["remove"] = removes
    replaces = []
    for c in CLASSES:
        old, new = rng.choice(HANDLES), rng.choice(HANDLES + ["h9"])
        o = copy.deepcopy(obj)
        o.replace_handle_reference(c, old, new)
        replaces.append(snap([c, old, new, o.serialize()]))
    rec["replace"] = replaces
    old, new = rng.choice(HANDLES), rng.choice(HANDLES + ["h9"])
    o = copy.deepcopy(obj)
    o.replace_citation_references(old, new)
    rec["citation"]["replace"] = snap([old, new, o.serialize()])
    hs = [rng.choice(HANDLES)]
    o = copy.deepcopy(obj)
    o.remove_citation_references(hs)
    rec["citation"]["remove"] = snap([hs, o.serialize()])
    if cls == "Place":
        rec["all_names"] = snap([n.serialize() for n in obj.get_all_names()])
    other = vary(rng, cls, obj)
    rec["other"] = snap(json_utils.object_to_dict(other))
    merged = copy.deepcopy(obj)
    merged.merge(copy.deepcopy(other))
    rec["merge"] = snap(merged.serialize())
    return rec


def main():
    rng = random.Random(20261222)
    cases = {"Place": [], "Repository": []}
    for _ in range(150):
        cases["Place"].append(record(rng, "Place", place(rng)))
        cases["Repository"].append(record(rng, "Repository", repository(rng)))
    new = {cls: snap({"serialize": getattr(lib, cls)().serialize(), "dict": json_utils.object_to_dict(getattr(lib, cls)())}) for cls in cases}
    schemas = {cls: getattr(lib, cls).get_schema() for cls in cases}
    fields = {cls: [list(f) for f in getattr(lib, cls).get_secondary_fields()] for cls in cases}
    OUT.write_text(
        json.dumps({"cases": cases, "new": new, "schemas": schemas, "secondary_fields": fields}, ensure_ascii=False, separators=(",", ":")) + "\n",
        encoding="utf-8",
    )
    print(f"{sum(len(c) for c in cases.values())} objects written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
