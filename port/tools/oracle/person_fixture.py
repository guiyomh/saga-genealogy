#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/person_oracle.json from the real Person and GenderStats of gramps/gen/lib.

Builds random persons through the Gramps setters, with every kind of child object (primary and alternate names with surnames and dates, event references with attributes, media references, addresses, attributes, urls, LDS ordinances, person references), handles drawn from small pools so that they repeat, Gramps IDs, genders, birth and death indexes (in the list, -1, past the end, negative) and privacy. For each person it records: `serialize()`, `json_utils.object_to_dict()`, `get_text_data_list()`, the referenced handles (direct and recursive), `matches_string` on a few patterns, `has_handle_reference` for every class and handle of the pools, the citation and note searches, the nickname, the birth and death references and the main parent family; then random mutations on copies (handle references removed and replaced for every class, birth and death references set, family lists changed, gender set, citation and note references changed) with the result. Pairs (the second often a modified copy of the first) record `merge` and the `_merge_*` helpers of `Person`. `GenderStats` records sequences of `count_person` and `uncount_person`. Also records the schema. The locale is English; the seed is fixed.
"""

import copy
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402
import names_fixture  # noqa: E402
import places_fixture  # noqa: E402
import refs_fixture  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "person_oracle.json"
lib = gramps_shim.load_lib_package()
ju = gramps_shim.load_lib("json_utils")
GenderStats = gramps_shim.load_lib("genderstats").GenderStats
Person = lib.Person

EVENTS = ["e1", "e2", "e3"]
PERSONS = ["p1", "p2", "p3"]
FAMILIES = ["f1", "f2", "f3"]
PLACES = ["", "pl1", "pl2"]
MEDIA = ["h1", "h2", "h3"]
NOTES = ["h1", "h2", "h3", "h4"]
CLASSES = ["Event", "Person", "Family", "Place", "Citation", "Media", "Note", "Tag", "Source"]
POOL = sorted(set(EVENTS + PERSONS + FAMILIES + PLACES + MEDIA + NOTES + ["t1", "zz"]))
PATTERNS = ["", "I00", "i0001", "an", "AN", "Wim", "Merged", "ten", "Godfather", "Amsterdam", "zz", "é"]


def json_copy(value):
    """A snapshot that later changes to the object cannot reach."""
    return json.loads(json.dumps(value))


def some(rng, pool, most=3):
    return [rng.choice(pool) for _ in range(rng.randint(0, most))]


def event_ref(rng):
    ref = refs_fixture.event_ref(rng)
    ref.set_reference_handle(rng.choice(EVENTS + [None]))
    return ref


def person_ref(rng):
    ref = names_fixture.random_personref(rng)
    ref.set_reference_handle(rng.choice(PERSONS + [None, ""]))
    return ref


def lds_ord(rng):
    o = names_fixture.random_ldsord(rng)
    o.set_place_handle(rng.choice(PLACES))
    o.set_family_handle(rng.choice(FAMILIES + [None, None]))
    return o


def media_ref(rng):
    ref = refs_fixture.media_ref(rng)
    ref.set_reference_handle(rng.choice(MEDIA + [None]))
    return ref


def attribute(rng):
    attr = refs_fixture.attribute(rng)
    if rng.random() < 0.15:
        attr.set_type(lib.AttributeType.NICKNAME)
    return attr


def name(rng):
    n = names_fixture.random_name(rng)
    if rng.random() < 0.3:
        n.set_first_name(rng.choice(["Willem", "Jan Piet", "?Ann", "Élise", ""]))
    return n


def similar_name(rng, n):
    other = names_fixture.copy_of(n)
    r = rng.random()
    if r < 0.3:
        other.set_privacy(not other.get_privacy())
    elif r < 0.5:
        other.add_note(rng.choice(NOTES))
    elif r < 0.6:
        other.set_first_name("Cain")
    return other


def index(rng, n):
    return rng.choice([-1, -1, -1, 0, 0, 1, 2, n - 1, n, n + 1, -2])


def person(rng):
    p = Person()
    p.set_handle(rng.choice([None, "P1", "P2"]))
    p.set_gramps_id(rng.choice([None, "", "I0001", "I0002", "I0001"]))
    p.set_gender(rng.choice([0, 1, 2, 3]))
    p.set_primary_name(name(rng) if rng.random() < 0.8 else lib.Name())
    for _ in range(rng.randint(0, 3)):
        if p.alternate_names and rng.random() < 0.4:
            p.add_alternate_name(similar_name(rng, rng.choice(p.alternate_names)))
        elif rng.random() < 0.2:
            p.add_alternate_name(similar_name(rng, p.get_primary_name()))
        else:
            p.add_alternate_name(name(rng))
    for _ in range(rng.randint(0, 4)):
        p.event_ref_list.append(event_ref(rng))
    p.birth_ref_index = index(rng, len(p.event_ref_list))
    p.death_ref_index = index(rng, len(p.event_ref_list))
    p.family_list = some(rng, FAMILIES)
    p.parent_family_list = some(rng, FAMILIES)
    for _ in range(rng.randint(0, 2)):
        p.add_media_reference(media_ref(rng))
    for _ in range(rng.randint(0, 2)):
        p.add_address(places_fixture.make("Address", rng))
    for _ in range(rng.randint(0, 3)):
        p.add_attribute(attribute(rng))
    for _ in range(rng.randint(0, 2)):
        p.add_url(places_fixture.make("Url", rng))
    for _ in range(rng.randint(0, 3)):
        p.add_lds_ord(lds_ord(rng))
    for h in some(rng, NOTES):
        p.add_citation(h)
    for h in some(rng, NOTES):
        p.add_note(h)
    p.set_change_time(rng.choice([0, 1, 1700000000]))
    for h in some(rng, ["t1", "t2"], 2):
        p.add_tag(h)
    p.set_privacy(rng.random() < 0.3)
    for _ in range(rng.randint(0, 3)):
        p.add_person_ref(person_ref(rng))
    return p


def copy_of(p):
    return Person().unserialize(copy.deepcopy(p.serialize()))


def similar(rng, p):
    """A copy of `p` with a few changes, so that its children are often equal or identical to the original's."""
    other = copy_of(p)
    fresh = person(rng)
    for _ in range(rng.randint(0, 4)):
        r = rng.random()
        if r < 0.1:
            other.set_privacy(not other.get_privacy())
        elif r < 0.2:
            other.set_gramps_id(fresh.get_gramps_id())
        elif r < 0.3:
            other.set_primary_name(fresh.get_primary_name())
        elif r < 0.4 and other.alternate_names:
            other.alternate_names[0] = similar_name(rng, other.alternate_names[0])
        elif r < 0.5 and other.event_ref_list:
            i = rng.randrange(len(other.event_ref_list))
            other.event_ref_list[i].set_privacy(not other.event_ref_list[i].get_privacy())
        elif r < 0.6:
            other.event_ref_list = fresh.event_ref_list
            other.birth_ref_index = fresh.birth_ref_index
            other.death_ref_index = fresh.death_ref_index
        elif r < 0.65 and other.person_ref_list:
            other.person_ref_list[0].set_privacy(True)
        elif r < 0.7:
            other.person_ref_list = fresh.person_ref_list
        elif r < 0.75:
            other.lds_ord_list = fresh.lds_ord_list
        elif r < 0.8:
            other.media_list = fresh.media_list
        elif r < 0.85:
            other.attribute_list = fresh.attribute_list
        elif r < 0.9:
            other.address_list = fresh.address_list
            other.urls = fresh.urls
        else:
            other.family_list = fresh.family_list
            other.parent_family_list = fresh.parent_family_list
            other.note_list = fresh.note_list
            other.citation_list = fresh.citation_list
            other.tag_list = fresh.tag_list
    return other


def pairs(handles):
    return [list(h) for h in handles]


def optional(obj):
    return None if obj is None else obj.serialize()


def describe(p):
    return json_copy(
        {
            "serialized": p.serialize(),
            "dict": ju.object_to_dict(p),
            "text": p.get_text_data_list(),
            "referenced": pairs(p.get_referenced_handles()),
            "recursive": pairs(p.get_referenced_handles_recursively()),
            "matches": [[p.matches_string(pat, False), p.matches_string(pat, True)] for pat in PATTERNS],
            "has_reference": [[p.has_handle_reference(cls, h) for h in POOL] for cls in CLASSES],
            "has_citation": [p.has_citation_reference(h) for h in NOTES],
            "has_note": [p.has_note_reference(h) for h in NOTES],
            "nick_name": p.get_nick_name(),
            "birth_ref": optional(p.get_birth_ref()),
            "death_ref": optional(p.get_death_ref()),
            "main_parents": p.get_main_parents_family_handle(),
        }
    )


def pool_for(cls):
    return {"Event": EVENTS, "Person": PERSONS, "Family": FAMILIES, "Place": PLACES, "Media": MEDIA}.get(cls, NOTES)


def mutation(rng, p):
    """One method that changes the person, applied to a copy: its name, arguments, return value and the result."""
    work = copy_of(p)
    op = rng.choice(["remove", "remove", "replace", "replace", "replace", "birth", "death", "family", "gender", "citation", "note"])
    args = []
    ret = None
    if op == "remove":
        cls = rng.choice(CLASSES)
        lst = some(rng, pool_for(cls))
        args = [cls, lst]
        try:
            work.remove_handle_references(cls, lst)
        except IndexError:
            return None
    elif op == "replace":
        cls = rng.choice(CLASSES)
        pool = pool_for(cls)
        old, new = rng.choice(pool), rng.choice(pool)
        if cls in ("Family", "Place") and (old == new or old == ""):
            # Gramps never returns: see port/notes.md, M2.
            return None
        args = [cls, old, new]
        work.replace_handle_reference(cls, old, new)
    elif op in ("birth", "death"):
        r = rng.random()
        if r < 0.2:
            ref, arg = None, None
        elif r < 0.6 and work.event_ref_list:
            ref = copy.deepcopy(rng.choice(work.event_ref_list))
            arg = ref.serialize()
        else:
            ref = event_ref(rng)
            arg = ref.serialize()
        args = [json_copy(arg)]
        (work.set_birth_ref if op == "birth" else work.set_death_ref)(ref)
    elif op == "family":
        method = rng.choice(["set_preferred_family_handle", "set_main_parent_family_handle", "remove_family_handle", "remove_parent_family_handle", "add_family_handle", "add_parent_family_handle"])
        h = rng.choice(FAMILIES)
        op, args = method, [h]
        ret = getattr(work, method)(h)
    elif op == "gender":
        g = rng.choice([0, 1, 2, 3, 4, -1])
        args = [g]
        try:
            work.set_gender(g)
            ret = True
        except ValueError:
            ret = False
    elif op == "citation":
        if rng.random() < 0.5:
            op, args = "replace_citation_references", [rng.choice(NOTES), rng.choice(NOTES)]
            work.replace_citation_references(*args)
        else:
            op, args = "remove_citation_references", [some(rng, NOTES)]
            work.remove_citation_references(*args)
    else:
        if rng.random() < 0.5:
            op, args = "replace_note_references", [rng.choice(NOTES), rng.choice(NOTES)]
            work.replace_note_references(*args)
        else:
            op, args = "remove_note_references", [some(rng, NOTES)]
            work.remove_note_references(*args)
    return json_copy({"op": op, "args": args, "ret": ret, "result": work.serialize()})


def objects(rng):
    cases = []
    for _ in range(200):
        p = person(rng)
        record = describe(p)
        record["mutations"] = [m for m in (mutation(rng, p) for _ in range(4)) if m is not None]
        cases.append(record)
    return cases


def merges(rng):
    cases = []
    for _ in range(200):
        a = person(rng)
        b = similar(rng, a) if rng.random() < 0.7 else person(rng)
        record = {"a": json_copy(a.serialize()), "b": json_copy(b.serialize())}
        for method in ("merge", "_merge_alternate_names", "_merge_event_ref_list", "_merge_person_ref_list"):
            work, acquisition = copy_of(a), copy_of(b)
            getattr(work, method)(acquisition)
            record[method] = json_copy(work.serialize())
        cases.append(record)
    return cases


def gender_stats(rng):
    cases = []
    for _ in range(40):
        stats = GenderStats()
        steps = []
        for _ in range(rng.randint(1, 12)):
            p = person(rng) if rng.random() < 0.9 else None
            undo = rng.random() < 0.3
            if undo:
                stats.uncount_person(p)
            else:
                stats.count_person(p)
            steps.append({"person": None if p is None else json_copy(p.serialize()), "undo": undo, "stats": [[k, list(v)] for k, v in stats.save_stats().items()]})
        cases.append(steps)
    return cases


def main():
    rng = random.Random(20261221)
    data = {
        "patterns": PATTERNS,
        "classes": CLASSES,
        "pool": POOL,
        "notes": NOTES,
        "objects": objects(rng),
        "merges": merges(rng),
        "gender_stats": gender_stats(rng),
        "schema": Person.get_schema(),
    }
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    mutations = sum(len(o["mutations"]) for o in data["objects"])
    print(f"{len(data['objects'])} persons, {mutations} mutations, {len(data['merges'])} merges, {len(data['gender_stats'])} gender stats sequences written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
