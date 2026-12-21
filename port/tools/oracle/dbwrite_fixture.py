#!/usr/bin/env python3
"""Write crates/saga-db/tests/data/dbwrite_oracle.json: what the `DbWriteBase` methods of gramps/gen/db/base.py do on example.gramps.

Runs the real Gramps (gramps_cli.py, fixed clock, deterministic handles) on the example tree, then a scripted list of steps, each in a transaction of its own:
`add_child_to_family`, `remove_child_from_family` (once on a family that it empties), `remove_parent_from_family` (and once on a person who is not a parent: the exception), `delete_person_from_database` (the home person, then the only parent of a family (childless when there is one)), `remove_family_relationships`, and `set_birth_death_index` of every person.

Records each step with the Gramps IDs it acts on and the transaction's description (or the exception's class), then every person and family the steps changed as `object_to_dict` without its change time, the removed Gramps IDs, and the home person.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db  # noqa: E402
import gramps_cli  # noqa: E402

OUT = gramps_cli.ROOT / "crates" / "saga-db" / "tests" / "data" / "dbwrite_oracle.json"


def state(obj):
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    data = object_to_dict(obj)
    data.pop("change", None)
    return data


def main():
    db = example_db()
    from gramps.gen.db import DbTxn  # noqa: PLC0415
    from gramps.gen.lib import ChildRefType  # noqa: PLC0415

    people = {p.gramps_id: p.handle for p in db.iter_people()}
    before_people = {p.gramps_id: state(p) for p in db.iter_people()}
    before_families = {f.gramps_id: state(f) for f in db.iter_families()}
    families = sorted(db.iter_families(), key=lambda f: f.gramps_id)
    steps = []

    def run(step, function):
        try:
            with DbTxn("step", db) as trans:
                function(trans)
                step["description"] = trans.get_description()
        except Exception as error:  # noqa: BLE001
            step["error"] = type(error).__name__
        steps.append(step)

    # A child added to a family that is not theirs.
    family = db.get_family_from_gramps_id("F0001")
    child = db.get_person_from_gramps_id("I0001")
    run(
        {"op": "add_child_to_family", "family": "F0001", "child": "I0001", "mrel": ChildRefType.ADOPTED, "frel": ChildRefType.BIRTH},
        lambda t: db.add_child_to_family(family, child, ChildRefType(ChildRefType.ADOPTED), ChildRefType(ChildRefType.BIRTH), t),
    )
    # A child removed from a family that keeps its parents, then from one that it empties.
    keeps = next(f for f in families if f.get_father_handle() and len(f.get_child_ref_list()) >= 2)
    child_id = db.get_person_from_handle(keeps.get_child_ref_list()[0].ref).gramps_id
    run({"op": "remove_child_from_family", "family": keeps.gramps_id, "child": child_id},
        lambda t: db.remove_child_from_family(people[child_id], keeps.handle, t))
    lone = next(
        (f for f in sorted(db.iter_families(), key=lambda f: f.gramps_id)
         if not f.get_father_handle() and not f.get_mother_handle() and len(f.get_child_ref_list()) == 1),
        None,
    )
    if lone is None:
        lone = next(f for f in sorted(db.iter_families(), key=lambda f: f.gramps_id)
                    if len(f.get_child_ref_list()) == 1 and bool(f.get_father_handle()) != bool(f.get_mother_handle()))
        parent = lone.get_father_handle() or lone.get_mother_handle()
        parent_id = db.get_person_from_handle(parent).gramps_id
        run({"op": "remove_parent_from_family", "family": lone.gramps_id, "person": parent_id},
            lambda t: db.remove_parent_from_family(parent, lone.handle, t))
        lone = db.get_family_from_handle(lone.handle)
    child_id = db.get_person_from_handle(lone.get_child_ref_list()[0].ref).gramps_id
    run({"op": "remove_child_from_family", "family": lone.gramps_id, "child": child_id},
        lambda t: db.remove_child_from_family(people[child_id], lone.handle, t))
    # A mother removed, then someone who is not a parent of the family.
    both = next(f for f in sorted(db.iter_families(), key=lambda f: f.gramps_id)
                if f.get_father_handle() and f.get_mother_handle() and f.get_child_ref_list())
    mother_id = db.get_person_from_handle(both.get_mother_handle()).gramps_id
    run({"op": "remove_parent_from_family", "family": both.gramps_id, "person": mother_id},
        lambda t: db.remove_parent_from_family(people[mother_id], both.handle, t))
    run({"op": "remove_parent_from_family", "family": both.gramps_id, "person": "I0001"},
        lambda t: db.remove_parent_from_family(people["I0001"], both.handle, t))
    # The home person, then a parent alone in a childless family.
    home = db.get_default_person()
    run({"op": "delete_person_from_database", "person": home.gramps_id},
        lambda t: db.delete_person_from_database(db.get_person_from_handle(home.handle), t))
    ordered = sorted(db.iter_families(), key=lambda f: f.gramps_id)
    single = [f for f in ordered if bool(f.get_father_handle()) != bool(f.get_mother_handle())]
    childless = next((f for f in single if not f.get_child_ref_list()), single[0])
    alone_id = db.get_person_from_handle(childless.get_father_handle() or childless.get_mother_handle()).gramps_id
    run({"op": "delete_person_from_database", "person": alone_id},
        lambda t: db.delete_person_from_database(db.get_person_from_handle(people[alone_id]), t))
    # A family with everything that references it.
    target = next(f for f in sorted(db.iter_families(), key=lambda f: f.gramps_id) if f.get_child_ref_list())
    run({"op": "remove_family_relationships", "family": target.gramps_id},
        lambda t: db.remove_family_relationships(target.handle, t))

    indexes = {}
    for person in db.iter_people():
        db.set_birth_death_index(person)
        indexes[person.gramps_id] = [person.birth_ref_index, person.death_ref_index]

    after_people = {p.gramps_id: state(p) for p in db.iter_people()}
    after_families = {f.gramps_id: state(f) for f in db.iter_families()}
    data = {
        "steps": steps,
        "people": {k: v for k, v in sorted(after_people.items()) if before_people.get(k) != v},
        "families": {k: v for k, v in sorted(after_families.items()) if before_families.get(k) != v},
        "removed_people": sorted(set(before_people) - set(after_people)),
        "removed_families": sorted(set(before_families) - set(after_families)),
        "home": db.get_default_handle(),
        "indexes": dict(sorted(indexes.items())),
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
