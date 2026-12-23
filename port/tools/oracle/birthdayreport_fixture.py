#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/birthdayreport.json: Gramps' Birthday and Anniversary Report (stage 8, batch 12a) on example.gramps.

- `menu`: the options of `BirthdayOptions`, as `report_fixture.menu_json` dumps them, and `after`: what its handlers change;
- `styles`: its default paragraph styles, and `draw` its graphics styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py).

The clock is fixed (gramps_cli.py): the year of the report defaults to 2026. `GenericFilter.apply` returns its matches in the order of a Python `set`, which changes with each run's hash seed and decides the order of a day's items; here they are sorted, as Saga returns them (`port/notes.md`, M8). Custom filters are loaded as the other fixtures load them (textreport_lib.open_example).
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from calendar_fixture import dumps  # noqa: E402
from tagreport_fixture import _stand_ins, para_styles  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Option sets: a name, then the options changed from the defaults, in the order they are set (`pid` before `filter`, whose names it changes). A country is given by name and recorded as its index in the option's items.
OPTION_SETS = [
    # The default options but the filter (the entire tree is long): I0044's descendants alive in 2026.
    ("default_descendants", {"pid": "I0044", "filter": 1}),
    # I0044's ancestors in 1855, the year of his birth: "birth" texts, weddings of the year left out, relationships.
    ("ancestors_birth_year_relationships", {"pid": "I0044", "filter": 3, "alive": False, "year": 1855, "relationships": True}),
    ("descendants_dead_too", {"pid": "I0044", "filter": 1, "alive": False, "year": 1950}),
    ("husband_surname_first", {"pid": "I0044", "filter": 2, "alive": False, "year": 1960, "maiden_name": "spouse_first"}),
    ("husband_surname_last_alive", {"pid": "I0044", "filter": 4, "year": 1930, "maiden_name": "spouse_last", "relationships": True}),
    ("anniversaries_only", {"pid": "I0044", "filter": 4, "alive": False, "year": 1990, "birthdays": False, "death_anniversaries": False}),
    # A death in the report's year: "death" in the language of the interface.
    ("births_and_deaths_1911", {"pid": "I0044", "filter": 1, "alive": False, "year": 1911, "anniversaries": False}),
    ("texts_ids_no_year", {"pid": "I0044", "filter": 3, "alive": False, "year": 2000, "titletext": "Our family", "text1": "", "text2": "Line two", "text3": "  ", "deadtxt": "+", "showyear": False, "inc_id": True, "name_format": 2}),
    ("holidays_leap_year", {"pid": "I0044", "filter": 3, "year": 2024, "country": "United States of America"}),
    # The entire tree, its one private person (I0988) left out; weddings only, to keep the fixture short.
    ("private_excluded", {"pid": "I0044", "incl_private": False, "year": 1990, "birthdays": False, "death_anniversaries": False}),
    ("french", {"pid": "I0044", "filter": 3, "trans": "fr", "alive": False, "year": 1999, "country": "France", "relationships": True}),
    ("german", {"pid": "I0044", "filter": 2, "trans": "de", "alive": False, "year": 1980, "relationships": True}),
    ("missing_person", {"pid": "I9999"}),
]


def resolve(db, changes):
    """The changes with a country's name replaced by its index in the option's items."""
    from gramps.plugins.textreport.birthdayreport import BirthdayOptions  # noqa: PLC0415

    out = {}
    for name, value in changes.items():
        if name == "country":
            items = BirthdayOptions("birthday_report", db).menu.get_option_by_name("country").get_items()
            value = next(v for v, d in items if d == value)
        out[name] = value
    return out


def draw_styles(options_class):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415

    sheet = StyleSheet()
    # `make_default_style` reads nothing of the options.
    options_class.__new__(options_class).make_default_style(sheet)
    draw = {}
    for name in sheet.get_draw_style_names():
        g = sheet.get_draw_style(name)
        draw[name] = [g.get_paragraph_style(), g.get_line_width(), list(g.get_fill_color()), g.get_shadow(), g.get_shadow_space()]
    return draw


def options_dump(db):
    from gramps.plugins.textreport.birthdayreport import BirthdayOptions  # noqa: PLC0415
    from report_fixture import menu_json, option_json  # noqa: PLC0415

    menu = BirthdayOptions("birthday_report", db).menu
    initial = menu_json(menu)
    option = menu.get_option_by_name
    after = {}
    option("filter").set_value(1)
    after["pid_available_filter_1"] = option("pid").get_available()
    option("filter").set_value(0)
    after["pid_available_filter_0"] = option("pid").get_available()
    option("pid").set_value("I0044")
    after["filter_pid_I0044"] = option_json("filter", option("filter"))
    option("name_format").set_value(2)
    after["filter_name_format_2"] = option_json("filter", option("filter"))
    option("pid").set_value("I9999")
    after["filter_pid_unknown"] = option_json("filter", option("filter"))
    return {"initial": initial, "after": after}


def main():
    db = open_example()
    _stand_ins()
    from gramps.plugins.textreport.birthdayreport import BirthdayOptions, BirthdayReport  # noqa: PLC0415

    runs = []
    for name, changes in OPTION_SETS:
        changes = resolve(db, changes)
        runs.append({"name": name, "changes": changes, **run_text_report(db, BirthdayReport, BirthdayOptions, "birthday_report", changes)})
    record = {
        "menu": options_dump(db),
        "styles": para_styles(BirthdayOptions),
        "draw": draw_styles(BirthdayOptions),
        "runs": runs,
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "birthdayreport.json"
    out.write_text(dumps(record) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
