#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/placereport.json: Gramps' Place report (stage 8, batch 12a) on example.gramps.

- `custom_filters`: the custom filters the runs use, a synthetic `custom_filters.xml` (the oracle's home has none);
- `menu`: the options of `PlaceOptions`, by category, as `report_fixture.menu_json` dumps them;
- `styles`: its default paragraph, table and cell styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py).

Python's set order: `GenericFilter.apply` returns its matches in the order of a Python `set` of handles, and the report lists the people of an event in the order of another (`list(set(person_list))`); both change with each run's hash seed. Here the matches are sorted and the people kept in the order they are found, as Saga does (`port/notes.md`, M6 and M8). The places chosen have plain ASCII titles, which sort alike with and without PyICU, so the fixture runs with the system Python.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

CUSTOM_XML = """<?xml version="1.0" encoding="utf-8"?>
<filters>
  <object type="Place">
    <filter name="two places">
      <rule class="RegExpIdOf" use_regex="True">
        <arg value="P15(85|53)"/>
      </rule>
    </filter>
  </object>
</filters>
"""

# P1458 (Loveland) has private data, living people and family events; P1585 and P1553 few events.
OPTION_SETS = [
    ("events", {"places": "P1585 P1458"}),
    ("people", {"places": "P1585 P1458", "center": "Person"}),
    ("filter_and_places", {"filter": 1, "places": "P1585 P9999"}),
    ("unknown_place", {"places": "P9999"}),
    ("private_excluded", {"places": "P1458", "incl_private": False}),
    ("private_excluded_people", {"places": "P1458", "incl_private": False, "center": "Person"}),
    ("living_excluded", {"places": "P1458", "living_people": 0}),
    ("living_replaced_people", {"places": "P1458 P1585", "center": "Person", "living_people": 3, "years_past_death": 20}),
    ("formats", {"places": "P1585 P1553", "name_format": 2, "place_format": 0, "date_format": 4}),
    ("french", {"trans": "fr", "places": "P1458"}),
    ("german_people", {"trans": "de", "places": "P1458", "center": "Person"}),
]


class OrderedSet:
    """`set` for `list(set(...))`: each item once, in the order given."""

    def __init__(self, items=()):
        self._items = list(dict.fromkeys(items))

    def __iter__(self):
        return iter(self._items)

    def __len__(self):
        return len(self._items)


def styles_dump(options_class):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415

    sheet = StyleSheet()
    # `make_default_style` reads nothing of the options.
    options_class.__new__(options_class).make_default_style(sheet)
    para = {}
    for name in sheet.get_paragraph_style_names():
        p = sheet.get_paragraph_style(name)
        f = p.get_font()
        para[name] = [
            [f.get_type_face(), f.get_size(), f.get_bold(), f.get_italic(), f.get_underline(), list(f.get_color())],
            p.get_header_level(),
            p.get_alignment(),
            [p.get_top_border(), p.get_left_border(), p.get_bottom_border(), p.get_right_border()],
            [p.get_left_margin(), p.get_right_margin(), p.get_top_margin(), p.get_bottom_margin(), p.get_first_indent()],
            p.get_padding(),
            list(p.get_background_color()),
            p.get_description(),
        ]
    tables = {}
    for name in sheet.get_table_style_names():
        t = sheet.get_table_style(name)
        tables[name] = [t.get_width(), t.get_columns(), [t.get_column_width(i) for i in range(t.get_columns())]]
    cells = {}
    for name in sheet.get_cell_style_names():
        c = sheet.get_cell_style(name)
        cells[name] = [c.get_padding(), [c.get_top_border(), c.get_left_border(), c.get_bottom_border(), c.get_right_border()], c.get_longlist()]
    return {"paragraphs": para, "tables": tables, "cells": cells}


def stand_ins():
    from gramps.gen import filters  # noqa: PLC0415
    from gramps.gen.filters import FilterList, _genericfilter  # noqa: PLC0415
    import gramps.plugins.textreport.placereport as placereport  # noqa: PLC0415

    apply = _genericfilter.GenericFilter.apply

    def sorted_apply(self, db, id_list=None, tupleind=None, user=None, tree=False):
        res = apply(self, db, id_list, tupleind, user, tree)
        return sorted(res) if id_list is not None and tupleind is None else res

    _genericfilter.GenericFilter.apply = sorted_apply
    placereport.set = OrderedSet
    fl = FilterList("")
    fl.loadString(CUSTOM_XML)
    filters.set_custom_filters(fl)


def main():
    db = open_example()
    stand_ins()
    from gramps.plugins.textreport.placereport import PlaceOptions, PlaceReport  # noqa: PLC0415
    from report_fixture import menu_json  # noqa: PLC0415

    runs = [
        {"name": name, "changes": changes, **run_text_report(db, PlaceReport, PlaceOptions, "place_report", changes)}
        for name, changes in OPTION_SETS
    ]
    menu = menu_json(PlaceOptions("place_report", db).menu)
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "placereport.json"
    record = {"custom_filters": CUSTOM_XML, "menu": menu, "styles": styles_dump(PlaceOptions), "runs": runs}
    out.write_text(json.dumps(record, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
