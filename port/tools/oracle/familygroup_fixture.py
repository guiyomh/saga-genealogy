#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/familygroup.json: Gramps' Family Group report (stage 8, batch 12a) on example.gramps.

- `menu`: the options of `FamilyGroupOptions`, by category, as `report_fixture.menu_json` dumps them, then what its handlers change (`after`);
- `styles`: its default paragraph, table and cell styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py).

The option sets are few and each on one family, or a few, to keep the fixture small. A filter's matches are sorted (`sort_filter_matches`), as Saga gives them.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import compact_dumps, open_example, run_text_report, sort_filter_matches, styles_json  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Every option the report adds, on.
ALL_ON = {
    "incParEvents": True,
    "incParAddr": True,
    "incParNotes": True,
    "incattrs": True,
    "incParNames": True,
    "inc_id": True,
    "incFamNotes": True,
    "incRelDates": True,
}

# F0017: I0044 and his wife, with family notes, attributes, an LDS ordinance and several events, the father's address, notes, attributes and alternate name; children married or not.
OPTION_SETS = [
    ("default", {"family_id": "F0017"}),
    ("everything", {"family_id": "F0017", **ALL_ON}),
    # Nothing optional: no marriage, no children's marriages, no fields for missing information.
    ("nothing", {"family_id": "F0017", "incParMar": False, "incChiMar": False, "missinginfo": False}),
    # F0026: three families down two generations.
    ("recursive", {"family_id": "F0026", "recursive": True}),
    ("recursive_generations", {"family_id": "F0026", "recursive": True, "generations": True, "missinginfo": False}),
    # The descendant families of F0026, without recursion.
    ("descendant_families", {"family_id": "F0026", "filter": 2, "missinginfo": False}),
    # F0701: no mother; F0170: a child of unknown gender.
    ("no_mother", {"family_id": "F0701"}),
    ("no_mother_no_missing", {"family_id": "F0701", "missinginfo": False}),
    ("unknown_gender", {"family_id": "F0170"}),
    # F0315: I0988, a private person.
    ("private_excluded", {"family_id": "F0315", "incl_private": False}),
    ("private_included", {"family_id": "F0315"}),
    # F0063: living people.
    ("living_excluded", {"family_id": "F0063", "living_people": 0}),
    ("living_replaced", {"family_id": "F0063", "living_people": 3, "incRelDates": True}),
    ("formats", {"family_id": "F0017", "name_format": 2, "place_format": 0, "date_format": 4, "incParEvents": True, "missinginfo": False}),
    ("french", {"family_id": "F0017", "trans": "fr", **ALL_ON}),
    ("german", {"family_id": "F0017", "trans": "de", **ALL_ON}),
    ("missing_family", {"family_id": "F9999"}),
]


def menu_dump(db):
    from gramps.plugins.textreport.familygroup import FamilyGroupOptions  # noqa: PLC0415
    from report_fixture import menu_json, option_json  # noqa: PLC0415

    menu = FamilyGroupOptions("family_group", db).menu
    initial = menu_json(menu)
    option = menu.get_option_by_name
    after = {}

    def state(name):
        return option_json(name, option(name))

    option("family_id").set_value("F0017")
    after["filter_family_F0017"] = state("filter")
    option("name_format").set_value(2)
    after["filter_name_format_2"] = state("filter")
    option("name_format").set_value(0)
    option("recursive").set_value(True)
    after["generations_recursive"] = state("generations")
    option("filter").set_value(2)
    after["recursive_filter_2"] = state("recursive")
    after["generations_filter_2"] = state("generations")
    after["family_id_filter_2"] = state("family_id")
    option("filter").set_value(1)
    after["family_id_filter_1"] = state("family_id")
    option("filter").set_value(0)
    after["recursive_filter_0"] = state("recursive")
    option("family_id").set_value("F9999")
    after["filter_family_unknown"] = state("filter")
    return {"initial": initial, "after": after}


def main():
    db = open_example()
    sort_filter_matches()
    from gramps.plugins.textreport.familygroup import FamilyGroup, FamilyGroupOptions  # noqa: PLC0415

    runs = [
        {"name": name, "changes": changes, **run_text_report(db, FamilyGroup, FamilyGroupOptions, "family_group", changes)}
        for name, changes in OPTION_SETS
    ]
    record = {"menu": menu_dump(db), "styles": styles_json(FamilyGroupOptions), "runs": runs}
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "familygroup.json"
    text = compact_dumps(record)
    assert json.loads(text) == record
    out.write_text(text, encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
