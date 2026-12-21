#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/relationship_lang_oracle.json: the strings of the relationship calculator of every language of gramps/plugins/rel/.

For each calculator `relplugins.gpr.py` registers, the fixture records, as indexes into the list `table` of the distinct results (a calculator gives the same string to many cases), on fixed cases in place of the random ones of Gramps' `test`:

- `single`: `get_single_relationship_string` for every `Ga`, `Gb` below `MAX` and three genders of person b, by birth without in-law, and in one of the three other cases (not by birth, in-law of a, in-law of b) in turn; the gender of person a and the paths to the common ancestor vary with `Ga` and `Gb`;
- `plural`, `sibling`, `partner`: `get_plural_relationship_string`, `get_sibling_relationship_string` and `get_partner_relationship_string`;
- `tree`, as values: `get_one_relationship` with `extra_info` and `get_all_relationships` for every ordered pair of the synthetic `relationship_tree.gramps`.

A call that raises, as some calculators do, gives `["raise", name of the exception]`. Gramps runs with `LANG=C`, so the partner strings the base class translates stay English.
"""

import importlib
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from calc_oracle import DATA_DIR  # noqa: E402

MAX = 16
GENDERS = [1, 0, 2]  # MALE, FEMALE, UNKNOWN
# (only_birth, in_law_a, in_law_b)
OTHER_CASES = [(False, False, False), (True, True, False), (True, False, True)]
TREE = Path(__file__).resolve().parents[3] / "crates" / "saga-calc" / "tests" / "data" / "relationship_tree.gramps"


def rel_path(length, seed, birth):
    """A fixed path of `length` steps up to the common ancestor: fathers and mothers by the bits of `seed`, then a family or a parent; not by birth makes the first step a non-birth one."""
    if length == 0:
        return ""
    steps = "".join("fm"[(seed >> i) & 1] for i in range(length - 1))
    steps += "a" if seed % 3 else "fm"[seed & 1]
    if not birth:
        steps = steps[0].upper() + steps[1:]
    return steps


def cases(ga, gb):
    yield (True, False, False)
    yield OTHER_CASES[(ga + gb) % 3]


def outcome(call):
    """The result of a call, or `["raise", name]` for the exception some calculators raise."""
    try:
        return call()
    except Exception as err:  # noqa: BLE001
        return ["raise", type(err).__name__]


def strings(rc):
    single = []
    for ga in range(MAX):
        for gb in range(MAX):
            gender_a = GENDERS[(ga * 7 + gb) % 3]
            for gender_b in GENDERS:
                for only_birth, in_law_a, in_law_b in cases(ga, gb):
                    rel_a = rel_path(ga, ga * 37 + gb, only_birth)
                    rel_b = rel_path(gb, gb * 41 + ga + 1, True)
                    single.append(outcome(lambda: rc.get_single_relationship_string(ga, gb, gender_a, gender_b, rel_a, rel_b, only_birth=only_birth, in_law_a=in_law_a, in_law_b=in_law_b)))
    plural = []
    for ga in range(MAX):
        for gb in range(MAX):
            for in_law_b in (False, True):
                plural.append(outcome(lambda: rc.get_plural_relationship_string(ga, gb, rel_path(ga, ga * 37 + gb, True), rel_path(gb, gb * 41 + ga + 1, True), in_law_a=False, in_law_b=in_law_b)))
    sibling = []
    for gender_a in GENDERS:
        for gender_b in GENDERS:
            for in_law_a, in_law_b in ((False, False), (True, False), (False, True)):
                for sib_type in range(5):
                    sibling.append(outcome(lambda: rc.get_sibling_relationship_string(sib_type, gender_a, gender_b, in_law_a=in_law_a, in_law_b=in_law_b)))
    partner = []
    for gender_a in GENDERS:
        for gender_b in GENDERS:
            for spouse_type in range(1, 9):
                partner.append(outcome(lambda: rc.get_partner_relationship_string(spouse_type, gender_a, gender_b)))
    return {"single": single, "plural": plural, "sibling": sibling, "partner": partner}


def tree(rc, db, people):
    out = []
    for a in people:
        pa = db.get_person_from_handle(a)
        for b in people:
            pb = db.get_person_from_handle(b)
            out.append([outcome(lambda: rc.get_one_relationship(db, pa, pb, extra_info=True)), outcome(lambda: rc.get_all_relationships(db, pa, pb))])
    return out


def main():
    gramps_cli.load()
    from gramps.gen.plug import BasePluginManager, PluginRegister  # noqa: PLC0415

    db = gramps_cli.open_db()
    gramps_cli.import_file(db, TREE)
    people = sorted(db.iter_person_handles())
    data = {}
    for plugin in PluginRegister.get_instance().relcalc_plugins():
        module = importlib.import_module("gramps.plugins.rel." + plugin.fname[:-3])
        rc = getattr(module, plugin.relcalcclass)()
        table = []
        index = {}

        def at(value):
            key = json.dumps(value, ensure_ascii=False)
            if key not in index:
                index[key] = len(table)
                table.append(value)
            return index[key]

        sections = {name: [at(v) for v in values] for name, values in strings(rc).items()}
        data[plugin.id] = {"table": table, **sections, "tree": tree(rc, db, people)}
    out = DATA_DIR / "relationship_lang_oracle.json"
    lines = ",\n".join(f" {json.dumps(k)}: {json.dumps(v, ensure_ascii=False, separators=(',', ':'))}" for k, v in data.items())
    out.write_text("{\n" + lines + "\n}\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
