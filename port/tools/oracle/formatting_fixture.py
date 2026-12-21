#!/usr/bin/env python3
"""Write crates/saga-app/tests/data/formatting_oracle.json: what `FormattingHelper` of gramps/gen/utils/libformatting.py gives on example.gramps.

Records, keyed by Gramps ID, without markup (`use_markup=False`) and with the fallback symbols (no `uistate`):
- `format_person` of every person, with 1, 3 and 5 lines;
- `format_relation` of every family, with 0, 1, 2 and 3 lines;
- `get_place_name` of every place, which cuts titles longer than 25 characters.
"""

import json
import sys
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db  # noqa: E402
import gramps_cli  # noqa: E402

OUT = gramps_cli.ROOT / "crates" / "saga-app" / "tests" / "data" / "formatting_oracle.json"


def main():
    db = example_db()
    from gramps.gen.utils.libformatting import FormattingHelper  # noqa: PLC0415

    helper = FormattingHelper(types.SimpleNamespace(db=db))
    people = {}
    for person in db.iter_people():
        people[person.gramps_id] = {str(n): helper.format_person(person, n) for n in (1, 3, 5)}
    families = {}
    for family in db.iter_families():
        families[family.gramps_id] = {str(n): helper.format_relation(family, n) for n in (0, 1, 2, 3)}
    places = {place.gramps_id: helper.get_place_name(place.handle) for place in db.iter_places()}
    data = {
        "people": dict(sorted(people.items())),
        "families": dict(sorted(families.items())),
        "places": dict(sorted(places.items())),
        "empty": [helper.format_person(None, 5), helper.format_relation(None, 3), helper.get_place_name("")],
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
