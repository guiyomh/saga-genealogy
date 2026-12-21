#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/grampstype_oracle.json from gramps/gen/lib/grampstype.py and its subclasses.

For every `GrampsType` subclass of `gramps/gen/lib`, records the class constants, the four maps the metaclass builds, the standard names and menus, then what Gramps computes for a fixed set of inputs: `set` from an integer, a string, a tuple and another type, `set_from_xml_str`, `unserialize`, `set_object_state`, and the result of `str`, `xml_str`, `serialize`, `is_custom`, `is_default` and every `__eq__` form. Also records the extra methods of `AttributeType`, `EventType`, `EventRoleType`, `NoteType` and `StyledTextTagType`.

The locale is the untranslated (English) one and preferences keep their Gramps defaults. A value Gramps fails to compute (a Python exception) is written as {"exception": name}.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

ROOT = gramps_shim.ROOT
OUT = ROOT / "crates" / "saga-model" / "tests" / "data" / "grampstype_oracle.json"

MODULES = [
    ("attrtype", "AttributeType"),
    ("childreftype", "ChildRefType"),
    ("eventroletype", "EventRoleType"),
    ("eventtype", "EventType"),
    ("familyreltype", "FamilyRelType"),
    ("markertype", "MarkerType"),
    ("nameorigintype", "NameOriginType"),
    ("nametype", "NameType"),
    ("notetype", "NoteType"),
    ("placetype", "PlaceType"),
    ("repotype", "RepositoryType"),
    ("srcattrtype", "SrcAttributeType"),
    ("srcmediatype", "SourceMediaType"),
    ("styledtexttagtype", "StyledTextTagType"),
    ("urltype", "UrlType"),
]

# Strings that match no Gramps type, or only with different spacing or case.
EXTRA_STRINGS = ["", " ", "x", "My own type", "birth", "BIRTH", "Unknown ", " Custom", "Été de l'an  II", "Ünïcode word"]


def guard(function):
    try:
        return function()
    except Exception as err:  # noqa: BLE001
        return {"exception": type(err).__name__}


def state(obj):
    return {
        "value": obj.value,
        "string": obj.string,
        "xml": obj.xml_str(),
        "serialize": list(obj.serialize()),
        "custom": obj.is_custom(),
        "default": obj.is_default(),
    }


def codes(cls):
    known = sorted({row[0] for row in cls._DATAMAP} | {cls._CUSTOM, cls._DEFAULT})
    return sorted(set(known) | {min(known) - 2, min(known) - 1, max(known) + 1, max(known) + 7, 99})


def strings(cls):
    found = []
    for row in cls._DATAMAP:
        for text in (row[1], row[2]):
            if text not in found:
                found.append(text)
    for text in EXTRA_STRINGS:
        if text not in found:
            found.append(text)
    return found


def samples(cls):
    """A few instances of every kind: listed values, custom, empty custom, unlisted code."""
    made = [cls(code) for code in codes(cls)]
    made += [cls(text) for text in ("My own type", "", "Ünïcode word")]
    return made


def describe(cls, other_types):
    record = {
        "class": cls.__name__,
        "custom": cls._CUSTOM,
        "default": cls._DEFAULT,
        "blacklist": cls._BLACKLIST,
        "datamap": [list(row) for row in cls._DATAMAP],
        "new": state(cls()),
        "i2s": [[k, v] for k, v in cls._I2SMAP.items()],
        "s2i": [[k, v] for k, v in cls._S2IMAP.items()],
        "i2e": [[k, v] for k, v in cls._I2EMAP.items()],
        "e2i": [[k, v] for k, v in cls._E2IMAP.items()],
        "standard_names": cls().get_standard_names(),
        "standard_xml": cls().get_standard_xml(),
        "menu": cls().get_menu(),
        "menu_standard_xml": cls().get_menu_standard_xml(),
    }
    record["from_int"] = [[code, state(cls(code))] for code in codes(cls)]
    record["from_str"] = [[text, state(cls(text))] for text in strings(cls)]
    xml = []
    for text in strings(cls):
        obj = cls()
        obj.set_from_xml_str(text)
        xml.append([text, state(obj)])
    record["from_xml_str"] = xml
    tuples = []
    for code in codes(cls):
        tuples.append([[code, "Tuple text"], state(cls((code, "Tuple text")))])
        tuples.append([[code], state(cls((code,)))])
    tuples.append([[], state(cls(()))])
    record["from_tuple"] = tuples
    record["unserialize"] = [[[code, "Kept?"], state(cls().unserialize((code, "Kept?")))] for code in codes(cls)]
    record["object_state"] = [
        [code, guard(lambda code=code: obj_state(cls, code))] for code in codes(cls)
    ]
    froms = []
    for other_cls in other_types:
        for other in samples(other_cls):
            froms.append([other_cls.__name__, list(other.serialize()), state(cls(other))])
    record["from_type"] = froms
    eqs = []
    sample = samples(cls)
    # Every listed value on the right, a spread of them on the left.
    for left in sample[::4] + sample[-3:]:
        row = {"left": list(left.serialize())}
        row["int"] = [[code, left == code] for code in codes(cls)]
        row["str"] = [[text, left == text] for text in strings(cls)]
        row["tuple"] = [
            [[code, text], left == (code, text)]
            for code in codes(cls)
            for text in ("", "My own type")
        ]
        row["type"] = [[list(right.serialize()), left == right, left != right] for right in sample]
        eqs.append(row)
    record["eq"] = eqs
    return record


def obj_state(cls, code):
    obj = cls()
    obj.set_object_state({"value": code, "string": "State text"})
    return {"state": state(obj), "get": obj.get_object_state()}


def extras(classes):
    out = {}
    attr = classes["AttributeType"]
    out["attribute_type2base"] = [
        [code, guard(lambda code=code: attr(code).type2base())] for code in range(-20, 22)
    ] + [["custom", attr("My own type").type2base()]]
    event = classes["EventType"]
    predicates = [
        "is_birth",
        "is_baptism",
        "is_death",
        "is_burial",
        "is_birth_fallback",
        "is_death_fallback",
        "is_marriage",
        "is_marriage_fallback",
        "is_divorce",
        "is_divorce_fallback",
        "is_relationship_event",
    ]
    rows = []
    event_samples = samples(event) + [event(text) for text in ("Two words", "a  b\tc", " ", "X")]
    for obj in event_samples:
        rows.append(
            {
                "value": list(obj.serialize()),
                "predicates": [getattr(obj, name)() for name in predicates],
                "abbreviation": obj.get_abbreviation(),
                "is_type": [[name, obj.is_type(name)] for name in strings(event)],
            }
        )
    out["event"] = rows
    role = classes["EventRoleType"]
    out["event_role"] = [
        [list(obj.serialize()), obj.is_primary(), obj.is_family()] for obj in samples(role)
    ]
    note = classes["NoteType"]
    exceptions = [None, [], [4], [4, 20, 99], [19, 4, 4]]
    out["note_ignore_list"] = [[exc, note().get_ignore_list(exc)] for exc in exceptions]
    tag = classes["StyledTextTagType"]
    out["style_type"] = [[k, v.__name__] for k, v in tag.STYLE_TYPE.items()]
    out["style_default"] = [[k, v] for k, v in tag.STYLE_DEFAULT.items()]
    return out


def main():
    gramps_shim.load_lib("grampstype")
    classes = {}
    for module, name in MODULES:
        classes[name] = getattr(gramps_shim.load_lib(module), name)
    # Setting from another type: same class, and two classes with other custom codes.
    records = []
    for _, name in MODULES:
        cls = classes[name]
        others = [cls, classes["EventType"], classes["ChildRefType"], classes["StyledTextTagType"]]
        unique = []
        for other in others:
            if other not in unique:
                unique.append(other)
        records.append(describe(cls, unique))
    data = {"types": records, "extras": extras(classes)}
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    cases = sum(len(r["from_int"]) + len(r["from_str"]) + len(r["from_xml_str"]) + len(r["from_tuple"]) + len(r["from_type"]) + len(r["eq"]) for r in records)
    print(f"{len(records)} types, {cases} cases written to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
