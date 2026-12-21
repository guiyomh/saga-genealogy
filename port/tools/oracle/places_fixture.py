#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/places_oracle.json from the real Location, Url, Address, PlaceName, PlaceRef and Researcher of gramps/gen/lib, with the UrlBase and AddressBase mixins.

Builds random objects through the Gramps setters (with dates, handles, privacy and types) and records for each: serialize, json_utils.object_to_dict, get_text_data_list, get_referenced_handles_recursively, matches_string on a few patterns, and the class's own methods (get_full_path, get_address_lines, is_empty, get). For pairs where the second object is a variation of the first: is_equivalent and the result of merge. For random url and address lists: _merge_url_list and _merge_address_list. And the schema of each class. The seed is fixed.
"""

import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "places_oracle.json"
lib = gramps_shim.load_lib_package()
json_utils = gramps_shim.load_lib("json_utils")
Date = lib.Date
UrlType = lib.UrlType

WORDS = ["", "", "Amsterdam", "amsterdam", "Main Street 1", "NL", "Noord-Holland", "Zuid", "1012 AB", "+31 20", "Évreux", "ß"]
HANDLES = ["h1", "h2", "h3", "h4"]
PATHS = [
    "",
    "example.com",
    "http://example.com",
    "HTTP://Example.com/x?q=1#f",
    "mailto:a@b.nl",
    "a@b.nl",
    "ftp://files.nl",
    "files.nl",
    "news:comp.lang",
    "a1+.-:rest",
    "1abc:rest",
    ":nothing",
    " \thttp://spaced.nl",
    "\x01x-y:z",
    "ht\ntp:split",
    "é:x",
    "a b:c",
    "c:\\path",
]
PATTERNS = [("am", False), ("AM", True), ("Am", True), ("x", False), ("", False), (".nl", False)]


def rand_date(rng):
    kind = rng.choice(["empty", "empty", "ymd", "ymd", "about", "text", "year", "range"])
    date = Date()
    if kind == "ymd":
        date.set_yr_mon_day(rng.choice([1800, 1900, 1999]), rng.choice([0, 1, 12]), rng.choice([0, 5]))
    elif kind == "about":
        date.set(Date.QUAL_NONE, Date.MOD_ABOUT, Date.CAL_GREGORIAN, (5, 12, 1999, False))
    elif kind == "text":
        date.set(Date.QUAL_NONE, Date.MOD_TEXTONLY, Date.CAL_GREGORIAN, Date.EMPTY, text=rng.choice(["circa", "unknown"]))
    elif kind == "year":
        date.set(rng.choice([Date.QUAL_NONE, Date.QUAL_ESTIMATED]), Date.MOD_NONE, Date.CAL_GREGORIAN, (0, 0, 1999, False))
    elif kind == "range":
        date.set(Date.QUAL_NONE, Date.MOD_RANGE, Date.CAL_GREGORIAN, (0, 0, 1900, False, 0, 0, 1910, False))
    return date


def rand_type(rng):
    choice = rng.choice([-1, 0, 1, 2, 3, 4, 7, "str"])
    t = UrlType()
    if choice == 0:
        t.set((0, rng.choice(["Blog", "Wiki"])))
    elif choice == "str":
        t.set(rng.choice(["E-mail", "Web Home", "Forum"]))
    else:
        t.set(choice)
    return t


def fill_location(rng, obj):
    for setter in ("set_street", "set_locality", "set_city", "set_county", "set_state", "set_country", "set_postal_code", "set_phone"):
        getattr(obj, setter)(rng.choice(WORDS))


def make(cls, rng):
    if cls == "Location":
        obj = lib.Location()
        fill_location(rng, obj)
        obj.set_parish(rng.choice(WORDS))
    elif cls == "Url":
        obj = lib.Url()
        obj.set_path(rng.choice(PATHS))
        obj.set_description(rng.choice(WORDS))
        obj.type = rand_type(rng)
        obj.set_privacy(rng.random() < 0.3)
    elif cls == "Address":
        obj = lib.Address()
        fill_location(rng, obj)
        obj.set_privacy(rng.random() < 0.3)
        obj.set_date_object(rand_date(rng))
        obj.citation_list = [rng.choice(HANDLES) for _ in range(rng.randint(0, 3))]
        obj.note_list = [rng.choice(HANDLES) for _ in range(rng.randint(0, 3))]
    elif cls == "PlaceName":
        obj = lib.PlaceName(value=rng.choice(WORDS), lang=rng.choice(["", "nl", "fr"]))
        obj.set_date_object(rand_date(rng))
    elif cls == "PlaceRef":
        obj = lib.PlaceRef()
        obj.set_reference_handle(rng.choice([None, "h1", "h2"]))
        obj.set_date_object(rand_date(rng))
    elif cls == "Researcher":
        obj = lib.Researcher()
        fill_location(rng, obj)
        obj.set_name(rng.choice(WORDS))
        obj.set_address(rng.choice(WORDS))
        obj.set_email(rng.choice(WORDS))
    return obj


def vary(cls, rng, obj):
    """A copy of obj with one or two attributes changed, so that pairs are often EQUAL or IDENTICAL."""
    other = getattr(lib, cls)(obj)
    for _ in range(rng.randint(0, 2)):
        what = rng.choice(["privacy", "text", "date", "handles", "type", "path", "ref", "lang", "quality", "nothing"])
        if what == "privacy" and hasattr(other, "set_privacy"):
            other.set_privacy(not other.get_privacy())
        elif what == "text" and hasattr(other, "set_city"):
            other.set_city(rng.choice(WORDS))
        elif what == "text" and cls == "PlaceName":
            other.set_value(rng.choice(WORDS))
        elif what == "text" and cls == "Url":
            other.set_description(rng.choice(WORDS))
        elif what == "date" and hasattr(other, "set_date_object"):
            other.set_date_object(rand_date(rng))
        elif what == "handles" and cls == "Address":
            other.citation_list = [rng.choice(HANDLES) for _ in range(rng.randint(0, 3))]
            other.note_list = [rng.choice(HANDLES) for _ in range(rng.randint(0, 3))]
        elif what == "type" and cls == "Url":
            other.type = rand_type(rng)
        elif what == "path" and cls == "Url":
            other.set_path(rng.choice(PATHS))
        elif what == "ref" and cls == "PlaceRef":
            other.set_reference_handle(rng.choice([None, "h1", "h2"]))
        elif what == "quality" and hasattr(other, "set_date_object"):
            # Same sort value, other serialization: EQUAL, as Gramps compares dates by sort value.
            date = Date(other.get_date_object())
            date.set_quality(Date.QUAL_CALCULATED)
            other.set_date_object(date)
        elif what == "lang" and cls == "PlaceName":
            other.set_language(rng.choice(["", "nl", "fr"]))
    return other


def record(cls, obj):
    rec = {
        "serialize": obj.serialize(),
        "dict": json_utils.object_to_dict(obj),
        "text": obj.get_text_data_list(),
    }
    if cls != "Researcher":
        rec["handles"] = [list(t) for t in obj.get_referenced_handles_recursively()]
        rec["matches"] = [obj.matches_string(p, c) for p, c in PATTERNS]
    if cls in ("Location", "Address", "Researcher"):
        rec["address_lines"] = obj.get_address_lines()
    if cls in ("Location", "Researcher"):
        rec["is_empty"] = obj.is_empty()
    if cls == "Researcher":
        rec["get"] = obj.get()
    if cls == "Url":
        rec["full_path"] = obj.get_full_path()
        rec["scheme"] = obj.parse_path().scheme
    # serialize() returns the object's own handle lists, which a later merge changes: snapshot the record.
    return json.loads(json.dumps(rec))


def main():
    rng = random.Random(20261221)
    classes = ["Location", "Url", "Address", "PlaceName", "PlaceRef", "Researcher"]
    objects = []
    pairs = []
    for cls in classes:
        for _ in range(150):
            a = make(cls, rng)
            objects.append({"class": cls, **record(cls, a)})
            if cls == "Researcher":
                continue
            b = vary(cls, rng, a)
            pair = json.loads(json.dumps({"class": cls, "a": a.serialize(), "b": b.serialize(), "equivalent": a.is_equivalent(b)}))
            if hasattr(a, "merge"):
                a.merge(b)
                pair["merged"] = a.serialize()
            pairs.append(pair)
    # Every path with every url type, for get_full_path.
    for path in PATHS:
        for code in (-1, 0, 1, 2, 3, 4):
            url = lib.Url()
            url.set_path(path)
            url.set_type(code)
            objects.append({"class": "Url", **record("Url", url)})
    lists = []
    for kind in ("url", "address"):
        cls = "Url" if kind == "url" else "Address"
        for _ in range(150):
            mine = [make(cls, rng) for _ in range(rng.randint(0, 3))]
            theirs = [vary(cls, rng, rng.choice(mine)) if mine and rng.random() < 0.6 else make(cls, rng) for _ in range(rng.randint(0, 3))]
            if theirs and rng.random() < 0.3:
                # A repeated addendum: Gramps compares it only with the original list, so both copies are appended.
                theirs.append(getattr(lib, cls)(theirs[-1]))
            holder, acquisition = (lib.UrlBase(), lib.UrlBase()) if kind == "url" else (lib.AddressBase(), lib.AddressBase())
            if kind == "url":
                holder.set_url_list(mine)
                acquisition.set_url_list(theirs)
                start, other = json.loads(json.dumps([holder.serialize(), acquisition.serialize()]))
                holder._merge_url_list(acquisition)
            else:
                holder.set_address_list(mine)
                acquisition.set_address_list(theirs)
                start, other = json.loads(json.dumps([holder.serialize(), acquisition.serialize()]))
                holder._merge_address_list(acquisition)
            lists.append({"kind": kind, "mine": start, "theirs": other, "merged": holder.serialize()})
    schemas = {cls: getattr(lib, cls).get_schema() for cls in classes if cls != "Researcher"}
    OUT.write_text(
        json.dumps({"patterns": PATTERNS, "objects": objects, "pairs": pairs, "lists": lists, "schemas": schemas}, ensure_ascii=False, separators=(",", ":")) + "\n",
        encoding="utf-8",
    )
    print(f"{len(objects)} objects, {len(pairs)} pairs, {len(lists)} lists written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
