#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/relationship_oracle.json: what gramps/gen/relationship.py says of pairs of people of example.gramps, and the strings of its calculator.

Gramps' own tests (`_test`, `_testsibling`, `_test_spouse`, `_test_plural`) print random cases for a person to read. The fixture records the same calls on fixed cases instead:

- `strings`: `get_single_relationship_string` for every `Ga`, `Gb` below `MAX`, three genders and four birth and in-law cases, `get_plural_relationship_string`, `get_sibling_relationship_string` and `get_partner_relationship_string` for every type and gender;
- `pairs`: for pairs of people of example.gramps, `get_relationship_distance_new` (all paths, and the default shortest birth path), `collapse_relations`, `get_one_relationship` with `extra_info`, `get_all_relationships`, `get_sibling_type` and the partner types. The pairs are a person with many relatives against every fourth person, and back from every twelfth, and two more people against every sixteenth. A pair with no relationship and no message is recorded by its handles alone;
- `tree`: the same for every ordered pair of the synthetic `relationship_tree.gramps`, which has what example.gramps lacks: a child in two families of one parent, siblings through a family without parents, adopted, foster and step children, a divorce, an annulment, and a loop.
"""

import copy
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from calc_oracle import example_db, write  # noqa: E402

MAX = 30
GENDERS = [1, 0, 2]  # MALE, FEMALE, UNKNOWN
# (only_birth, in_law_a, in_law_b)
CASES = [(True, False, False), (False, False, False), (True, True, False), (True, False, True)]
# The person of example.gramps with the most relatives, and two more with many.
HUB = "Q9TJQCXDL1599L2B2Z"
OTHERS = ["6PMKQC9E5DGI1CZQZV", "IIWKQCGUQAXEQTZGL7"]
TREE = Path(__file__).resolve().parents[3] / "crates" / "saga-calc" / "tests" / "data" / "relationship_tree.gramps"


def rel_path(length, gender_first, birth):
    """A fixed path of `length` steps up, alternating father and mother, the last a family; not by birth makes the first step a non-birth one."""
    if length == 0:
        return ""
    steps = "".join("fm"[(i + gender_first) % 2] for i in range(length - 1)) + "a"
    if not birth:
        steps = steps[0].upper() + steps[1:]
    return steps


def strings(rc):
    single = []
    for ga in range(MAX):
        for gb in range(MAX):
            for gender_b in GENDERS:
                for only_birth, in_law_a, in_law_b in CASES:
                    rel_a = rel_path(ga, ga % 2, only_birth)
                    rel_b = rel_path(gb, gb % 2, True)
                    single.append(rc.get_single_relationship_string(ga, gb, 1, gender_b, rel_a, rel_b, only_birth=only_birth, in_law_a=in_law_a, in_law_b=in_law_b))
    plural = []
    for ga in range(MAX):
        for gb in range(MAX):
            for in_law_b in (False, True):
                plural.append(rc.get_plural_relationship_string(ga, gb, rel_path(ga, 0, True), rel_path(gb, 1, True), in_law_a=False, in_law_b=in_law_b))
    sibling = []
    for gender_b in GENDERS:
        for in_law in (False, True):
            for sib_type in range(5):
                sibling.append(rc.get_sibling_relationship_string(sib_type, 1, gender_b, in_law_a=in_law))
    partner = []
    for gender_b in GENDERS:
        for spouse_type in range(1, 9):
            partner.append(rc.get_partner_relationship_string(spouse_type, 1, gender_b))
    return {"single": single, "plural": plural, "sibling": sibling, "partner": partner}


def outcome(call):
    try:
        return call()
    except Exception as err:  # noqa: BLE001
        return ["raise", type(err).__name__]


def pair(rc, db, a, b):
    pa = db.get_person_from_handle(a)
    pb = db.get_person_from_handle(b)
    dist, msg = rc.get_relationship_distance_new(db, pa, pb, all_dist=True, all_families=True, only_birth=False)
    dist = copy.deepcopy(dist)
    if dist[0][0] == -1 and not msg:
        return [a, b]
    short, short_msg = rc.get_relationship_distance_new(db, pa, pb)
    collapsed = rc.collapse_relations(copy.deepcopy(dist))
    return {
        "a": a,
        "b": b,
        "dist": dist,
        "msg": msg,
        "short": short,
        "short_msg": short_msg,
        "collapsed": collapsed,
        "one": rc.get_one_relationship(db, pa, pb, extra_info=True),
        "all": rc.get_all_relationships(db, pa, pb),
        "sibling_type": outcome(lambda: rc.get_sibling_type(db, pa, pb)),
        "spouse_types": rc._get_spouse_type(db, pa, pb, all_rel=True),
    }


def main():
    db = example_db()
    from gramps.gen.relationship import RelationshipCalculator  # noqa: PLC0415

    rc = RelationshipCalculator()
    people = sorted(db.iter_person_handles())
    pairs = [pair(rc, db, HUB, other) for other in people[::4]]
    pairs += [pair(rc, db, other, HUB) for other in people[1::12]]
    for hub in OTHERS:
        pairs += [pair(rc, db, hub, other) for other in people[::16]]
    tree_db = gramps_cli.open_db()
    gramps_cli.import_file(tree_db, TREE)
    tree_people = sorted(tree_db.iter_person_handles())
    tree = [pair(rc, tree_db, a, b) for a in tree_people for b in tree_people]
    data = {
        "depth": rc.get_depth(),
        "strings": strings(rc),
        "pairs": pairs,
        "tree": tree,
    }
    write("relationship_oracle.json", data)


if __name__ == "__main__":
    main()
