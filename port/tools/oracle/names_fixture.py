#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/names_oracle.json from the real Surname, SurnameBase, Name, LdsOrd, LdsOrdBase, PersonRef, ChildRef and GenderStats of gramps/gen/lib.

Builds random objects through the Gramps setters (with surnames, dates, handles, types with custom and unlisted codes, privacy) and records for each: `serialize()`, `json_utils.object_to_dict()`, `get_text_data_list()`, `get_referenced_handles_recursively()`, `matches_string` on a few patterns, and the methods of its class. Pairs (the second often a modified copy of the first) record `is_equivalent` and the result of `merge` both ways; the mixins record `_merge_surname_list` and `_merge_lds_ord_list`, `set_primary_surname` and `get_primary_surname`. GenderStats records a random sequence of `count_name` and `_set_stats` with `guess_gender`. Also records the schema of each class. The locale is English; the seed is fixed.
"""

import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "names_oracle.json"
lib = gramps_shim.load_lib_package()
ju = gramps_shim.load_lib("json_utils")
Date = lib.Date

TEXTS = ["", "", "van", "de", "Oranje", "Nassau", "y", "-", " Jan ", "Jan Piet", "?Ann", "Mc/Donald", "Élise", "ÆØÅ", "o'Brien", "Willem"]
HANDLES = ["", "h1", "h2", "h3", "h4"]
PATTERNS = ["", "an", "AN", "van", "Birth", "e", "zz", "É", "é"]


def pick_text(rng):
    return rng.choice(TEXTS)


def handle_list(rng):
    return [rng.choice(HANDLES[1:]) for _ in range(rng.randint(0, 3))]


def opt_handle(rng):
    return rng.choice([None, None, "", "h1", "h2", "p1"])


def gramps_type(rng, cls, codes):
    """A type from a listed code, the custom code with a text, or an unlisted code."""
    t = cls()
    r = rng.random()
    if r < 0.15:
        t.set((cls._CUSTOM, rng.choice(["Mine", "Birth Name", "Inherited", "Unknown", ""])))
    elif r < 0.2:
        t.set(rng.choice([99, -7]))
    else:
        t.set(rng.choice(codes))
    return t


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


def random_surname(rng):
    s = lib.Surname()
    s.set_surname(pick_text(rng))
    s.set_prefix(rng.choice(["", "", "van", "de", " von "]))
    s.set_connector(rng.choice(["", "", "y", "-"]))
    if rng.random() < 0.4:
        s.set_primary(False)
    s.set_origintype(gramps_type(rng, lib.NameOriginType, list(range(-1, 13))))
    return s


def random_name(rng):
    n = lib.Name()
    n.set_privacy(rng.random() < 0.3)
    for _ in range(rng.randint(0, 3)):
        n.add_surname(random_surname(rng))
    for h in handle_list(rng):
        n.add_citation(h)
    for h in handle_list(rng):
        n.add_note(h)
    n.set_date_object(random_date(rng))
    n.set_first_name(pick_text(rng))
    n.set_suffix(rng.choice(["", "", "Jr.", "III"]))
    n.set_title(rng.choice(["", "", "Dr.", "Graaf"]))
    n.set_type(gramps_type(rng, lib.NameType, [-1, 1, 2, 3]))
    n.set_group_as(rng.choice(["", "", "Oranje"]))
    n.set_sort_as(rng.choice([0, 0, 1, 2, 5]))
    n.set_display_as(rng.choice([0, 0, 1, 4]))
    n.set_call_name(pick_text(rng))
    n.set_nick_name(rng.choice(["", "", "Wim"]))
    n.set_family_nick_name(rng.choice(["", "", "Oranjes"]))
    return n


def random_ldsord(rng):
    o = lib.LdsOrd()
    for h in handle_list(rng):
        o.add_citation(h)
    for h in handle_list(rng):
        o.add_note(h)
    o.set_date_object(random_date(rng))
    o.set_type(rng.choice([0, 1, 2, 3, 4, 5, 0, 9]))
    o.set_place_handle(rng.choice(["", "", "pl1", "pl2"]))
    o.set_family_handle(opt_handle(rng))
    o.set_temple(rng.choice(["", "", "London, England", "SLAKE"]))
    o.set_status(rng.choice([0, 0, 1, 4, 13, 20]))
    o.set_privacy(rng.random() < 0.3)
    return o


def random_personref(rng):
    r = lib.PersonRef()
    r.set_privacy(rng.random() < 0.3)
    for h in handle_list(rng):
        r.add_citation(h)
    for h in handle_list(rng):
        r.add_note(h)
    r.set_reference_handle(opt_handle(rng))
    r.set_relation(rng.choice(["", "", "Godfather", "Witness", "godfather"]))
    return r


def random_childref(rng):
    r = lib.ChildRef()
    r.set_privacy(rng.random() < 0.3)
    for h in handle_list(rng):
        r.add_citation(h)
    for h in handle_list(rng):
        r.add_note(h)
    r.set_reference_handle(opt_handle(rng))
    codes = [0, 1, 2, 3, 4, 5, 6, 6, 6]
    r.set_father_relation(gramps_type(rng, lib.ChildRefType, codes))
    r.set_mother_relation(gramps_type(rng, lib.ChildRefType, codes))
    return r


BUILDERS = {
    "Surname": random_surname,
    "Name": random_name,
    "LdsOrd": random_ldsord,
    "PersonRef": random_personref,
    "ChildRef": random_childref,
}


def copy_of(obj):
    return type(obj)().unserialize(obj.serialize())


def mutate(rng, obj):
    """A copy of obj with a few changes, so that pairs are often EQUAL or IDENTICAL."""
    other = copy_of(obj)
    for _ in range(rng.randint(0, 2)):
        choice = rng.random()
        if hasattr(other, "set_privacy") and choice < 0.25:
            other.set_privacy(not other.get_privacy())
        elif hasattr(other, "add_note") and choice < 0.45:
            other.add_note(rng.choice(HANDLES[1:]))
        elif hasattr(other, "add_citation") and choice < 0.6:
            other.add_citation(rng.choice(HANDLES[1:]))
        elif isinstance(other, lib.ChildRef) and choice < 0.8:
            codes = [1, 2, 6, 6]
            if rng.random() < 0.5:
                other.set_father_relation(gramps_type(rng, lib.ChildRefType, codes))
            else:
                other.set_mother_relation(gramps_type(rng, lib.ChildRefType, codes))
        elif isinstance(other, lib.Name) and choice < 0.8:
            r = rng.random()
            if r < 0.4:
                other.add_surname(random_surname(rng))
            elif r < 0.7:
                other.set_date_object(random_date(rng))
            else:
                d = Date(other.get_date_object())
                d.set_quality(Date.QUAL_ESTIMATED)
                other.set_date_object(d)
        elif isinstance(other, lib.Surname) and choice < 0.8:
            # A custom origin type whose text is the standard name: the same text data, another tuple.
            other.set_origintype(lib.NameOriginType((0, str(other.get_origintype()))))
        elif isinstance(other, lib.LdsOrd) and choice < 0.8:
            if rng.random() < 0.5:
                other.set_place_handle(rng.choice(["", "pl1", "pl3"]))
            else:
                other.set_date_object(random_date(rng))
        else:
            fresh = BUILDERS[type(other).__name__](rng)
            if rng.random() < 0.5:
                return fresh
    return other


def handles(pairs):
    return [list(p) for p in pairs]


def extras(obj):
    """What the class offers beyond BaseObject, on a copy when the method changes the object."""
    out = {}
    if isinstance(obj, lib.Surname):
        out["is_empty"] = obj.is_empty()
    elif isinstance(obj, lib.Name):
        out["is_empty"] = obj.is_empty()
        out["get_name"] = obj.get_name()
        out["get_upper_name"] = obj.get_upper_name()
        out["get_regular_name"] = obj.get_regular_name()
        out["get_gedcom_name"] = obj.get_gedcom_name()
        out["get_gedcom_parts"] = obj.get_gedcom_parts()
        out["get_surname"] = obj.get_surname()
        out["get_upper_surname"] = obj.get_upper_surname()
        out["get_surnames"] = obj.get_surnames()
        out["get_prefixes"] = obj.get_prefixes()
        out["get_connectors"] = obj.get_connectors()
        c = copy_of(obj)
        out["get_group_name"] = c.get_group_name()
        out["get_primary"] = c.get_primary()
        out["after_get_primary"] = c.serialize()
        c = copy_of(obj)
        out["get_primary_surname"] = c.get_primary_surname().serialize()
        for nr in (0, 1, 2, 5):
            c = copy_of(obj)
            c.set_primary_surname(nr)
            out[f"set_primary_surname_{nr}"] = c.serialize()
    elif isinstance(obj, lib.LdsOrd):
        out["is_empty"] = obj.is_empty()
        out["type2xml"] = obj.type2xml()
        out["type2str"] = obj.type2str()
        out["status2xml"] = obj.status2xml()
        out["status2str"] = obj.status2str()
    return out


def record(obj):
    return {
        "class": type(obj).__name__,
        "serialize": obj.serialize(),
        "dict": ju.object_to_dict(obj),
        "text": obj.get_text_data_list(),
        "handles": handles(obj.get_referenced_handles_recursively()),
        "matches": [[p, obj.matches_string(p, False), obj.matches_string(p, True)] for p in PATTERNS],
        "extras": extras(obj),
    }


def merged(a, b):
    c = copy_of(a)
    c.merge(b)
    return c.serialize()


class SurnameHolder(lib.SurnameBase):
    pass


class LdsOrdHolder(lib.LdsOrdBase):
    pass


def mixin_merges(rng):
    cases = []
    for _ in range(150):
        if rng.random() < 0.5:
            mine, theirs = SurnameHolder(), SurnameHolder()
            items = [random_surname(rng) for _ in range(rng.randint(0, 3))]
            for s in items:
                mine.add_surname(copy_of(s))
            for _ in range(rng.randint(0, 3)):
                s = copy_of(rng.choice(items)) if items and rng.random() < 0.5 else random_surname(rng)
                if rng.random() < 0.3:
                    s.set_origintype(lib.NameOriginType((0, str(s.get_origintype()))))
                theirs.add_surname(s)
                if rng.random() < 0.3:
                    # The same new surname twice: Gramps compares it only with the surnames it had before, so both are added.
                    theirs.add_surname(copy_of(s))
            start = mine.serialize()
            mine._merge_surname_list(theirs)
            cases.append({"kind": "surname", "mine": start, "theirs": theirs.serialize(), "result": mine.serialize()})
        else:
            mine, theirs = LdsOrdHolder(), LdsOrdHolder()
            items = [random_ldsord(rng) for _ in range(rng.randint(0, 3))]
            for o in items:
                mine.add_lds_ord(copy_of(o))
            for _ in range(rng.randint(0, 3)):
                o = mutate(rng, rng.choice(items)) if items and rng.random() < 0.6 else random_ldsord(rng)
                theirs.add_lds_ord(o)
                if rng.random() < 0.3:
                    theirs.add_lds_ord(copy_of(o))
            start = mine.serialize()
            mine._merge_lds_ord_list(theirs)
            cases.append({"kind": "ldsord", "mine": start, "theirs": theirs.serialize(), "result": mine.serialize()})
    return cases


def gender_stats(rng):
    names = ["Jan", "Jan Piet", "?Ann", "Ann", "", " Jan", "Marie", "Marie-Anne", "Jan?"]
    sequences = []
    for _ in range(40):
        gs = lib.GenderStats()
        ops = []
        for _ in range(rng.randint(0, 12)):
            name = rng.choice(names)
            gender = rng.choice([0, 1, 2, 3, 7])
            if rng.random() < 0.8:
                gs.count_name(name, gender)
                ops.append(["count_name", name, gender])
            else:
                key = rng.choice(["Jan", "Ann", "Marie"])
                gs._set_stats(key, gender, 1)
                ops.append(["undo", key, gender])
        guesses = [[n, gs.guess_gender(n), list(gs.name_stats(n))] for n in names]
        sequences.append({"ops": ops, "stats": [[k, list(v)] for k, v in gs.save_stats().items()], "guesses": guesses})
    return sequences


def main():
    rng = random.Random(20261221)
    objects = []
    pairs = []
    for cls_name, builder in BUILDERS.items():
        for _ in range(120):
            a = builder(rng)
            b = mutate(rng, a)
            objects.append(record(a))
            pairs.append({
                "class": cls_name,
                "a": a.serialize(),
                "b": b.serialize(),
                "equivalent": a.is_equivalent(b),
                "a_merge_b": merged(a, b) if cls_name != "Surname" else a.serialize(),
                "b_merge_a": merged(b, a) if cls_name != "Surname" else b.serialize(),
            })
    # LDS ordinances with a single field set, for is_empty.
    for field, value in [("set_place_handle", "pl1"), ("set_family_handle", "f1"), ("set_family_handle", ""), ("set_temple", "SLAKE"), ("set_status", 2), ("set_type", 3)]:
        o = lib.LdsOrd()
        getattr(o, field)(value)
        objects.append(record(o))
    schemas = {name: getattr(lib, name).get_schema() for name in BUILDERS}
    data = {
        "objects": objects,
        "pairs": pairs,
        "mixins": mixin_merges(rng),
        "genderstats": gender_stats(rng),
        "schemas": schemas,
    }
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{len(objects)} objects, {len(pairs)} pairs written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
