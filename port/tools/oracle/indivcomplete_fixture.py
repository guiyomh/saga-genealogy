#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/indivcomplete.json: Gramps' Complete Individual report (stage 8, batch 12a) on example.gramps.

- `menu`: the options of `IndivCompleteOptions`, by category, as `report_fixture.menu_json` dumps them, then what its handlers change (`after`);
- `styles`: its default paragraph, table and cell styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py).

The option sets are few and each on one person, or a few, to keep the fixture small. A filter's matches are sorted (`sort_filter_matches`), as Saga gives them. The images are files of upstream/example/gramps; their paths are recorded relative to the test's directory (crates/saga-reports), as `../../upstream/...`, so the fixture does not depend on where the repository is.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import compact_dumps, open_example, run_text_report, sort_filter_matches, styles_json  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# The nine event groups after the first, none in a section of its own.
NO_SECTIONS = ",".join(["False"] * 9)

# I0044, the home person: two images (the first with attributes and a citation on its reference), an LDS ordinance and one in his family, tags, an association, an address, an alternate name with a note, attributes, events with notes, sources.
OPTION_SETS = [
    ("default", {"pid": "I0044"}),
    # Every option that is on by default, off; events in the order of the person.
    ("nothing", {"pid": "I0044", "sort": False, "incl_notes": False, "cites": False, "images": False, "incl_tags": False, "incl_attrs": False, "incl_census": False}),
    ("ids_name_title_endnotes", {"pid": "I0044", "inc_id": True, "name_title": True, "pageben": True, "incsrcnotes": True}),
    ("no_sections", {"pid": "I0044", "sections": NO_SECTIONS, "cites": False}),
    # I0623: one image, shown at the top only; the relationship to the home person.
    ("relationship", {"pid": "I0623", "incl_relname": True}),
    # I1123: a role other than primary.
    ("roles", {"pid": "I1123"}),
    # I0626 and their two descendants, one page each.
    ("descendants", {"pid": "I0626", "filter": 2, "cites": False}),
    # I0092: a private father.
    ("private_excluded", {"pid": "I0092", "incl_private": False}),
    # I0234: living, in a family with living people.
    ("living_replaced", {"pid": "I0234", "living_people": 3}),
    ("formats", {"pid": "I1123", "name_format": 2, "place_format": 0, "date_format": 4}),
    ("french", {"pid": "I0044", "trans": "fr", "inc_id": True, "incsrcnotes": True, "incl_relname": True}),
    ("german", {"pid": "I0044", "trans": "de", "inc_id": True, "incsrcnotes": True}),
    ("missing_person", {"pid": "I9999"}),
]


def relative_media(value):
    """The recorded calls and text with the paths under upstream/ written from crates/saga-reports."""
    text = json.dumps(value, ensure_ascii=False)
    for upstream in {str(gramps_cli.UPSTREAM), str(gramps_cli.UPSTREAM.resolve())}:
        text = text.replace(upstream + "/", "../../upstream/")
    return json.loads(text)


def menu_dump(db):
    from gramps.plugins.textreport.indivcomplete import IndivCompleteOptions  # noqa: PLC0415
    from report_fixture import menu_json, option_json  # noqa: PLC0415

    menu = IndivCompleteOptions("indiv_complete", db).menu
    initial = menu_json(menu)
    option = menu.get_option_by_name
    after = {}

    def state(name):
        return option_json(name, option(name))

    option("pid").set_value("I0044")
    after["filter_pid_I0044"] = state("filter")
    option("name_format").set_value(2)
    after["filter_name_format_2"] = state("filter")
    option("name_format").set_value(0)
    option("filter").set_value(1)
    after["pid_filter_1"] = state("pid")
    option("filter").set_value(3)
    after["pid_filter_3"] = state("pid")
    option("cites").set_value(False)
    after["incsrcnotes_no_cites"] = state("incsrcnotes")
    option("cites").set_value(True)
    after["incsrcnotes_cites"] = state("incsrcnotes")
    option("pid").set_value("I9999")
    after["filter_pid_unknown"] = state("filter")
    return {"initial": initial, "after": after}


def main():
    db = open_example()
    sort_filter_matches()
    from gramps.plugins.textreport.indivcomplete import IndivCompleteOptions, IndivCompleteReport  # noqa: PLC0415

    runs = [
        {"name": name, "changes": changes, **relative_media(run_text_report(db, IndivCompleteReport, IndivCompleteOptions, "indiv_complete", changes))}
        for name, changes in OPTION_SETS
    ]
    record = {"menu": menu_dump(db), "styles": styles_json(IndivCompleteOptions), "runs": runs}
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "indivcomplete.json"
    text = compact_dumps(record)
    assert json.loads(text) == record
    out.write_text(text, encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
