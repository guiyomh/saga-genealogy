#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/libholiday.json and calendar.json: the holidays of gramps/plugins/lib/libholiday.py and the content of Gramps' calendar report (stage 8).

`libholiday.json`: the countries `HolidayTable.get_countries` lists, then for every country and a few years (a leap year, years of an early and a late Easter, years on both sides of the rules' `if` conditions), every day that has holidays, with their names in Gramps' order.

`calendar.json`: for each option set, the report runs on example.gramps as the command line runs it (`Calendar`, `write_report`), on a document that records its drawing calls without their coordinates: the title box and its index mark, the texts it centres (the month's title, the weekday names, the day numbers, the three bottom lines) and each line of text drawn in a day's cell, with its style, its index mark and the day of the cell (the day whose number was drawn last: Gramps draws a day's number, then its texts). Borders, positions and sizes are not recorded: Saga lays the month out and fits its text its own way (`port/plans/etape-8.md`). So that every line is recorded, the document's usable height is very large (Gramps stops drawing the lines a cell cannot hold) and `string_trim` keeps the whole line (Gramps cuts a line to the cell's width with its own text metrics). Also `options`: the report's menu, dumped as report_fixture.py dumps menus, and what its handlers change.

`GenericFilter.apply` returns its matches in the order of a Python `set`, which changes with each run's hash seed; here they are sorted, as Saga returns them (`port/notes.md`, M8). The clock is fixed (gramps_cli.py): the year of the calendar defaults to 2026.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from ancestortree_fixture import mark_json  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

HOLIDAY_YEARS = [1690, 1950, 1999, 2006, 2008, 2011, 2024, 2026, 2038]

# Option sets: a name, then the options changed from the defaults, in the order they are set (`pid` before `filter`, whose names it changes). A country is given by name and recorded as its index in the option's items.
OPTION_SETS = [
    ("default", {"pid": "I0044"}),
    ("leap_year_sunday_usa", {"pid": "I0044", "year": 2024, "start_dow": 7, "country": "United States of America"}),
    ("all_people_france_deaths", {"pid": "I0044", "year": 1990, "alive": False, "country": "France", "include_death_date": True}),
    ("jewish_no_anniversaries", {"pid": "I0044", "year": 2008, "alive": False, "anniversaries": False, "country": "Jewish Holidays", "start_dow": 3}),
    ("no_birthdays_finland_late_easter", {"pid": "I0044", "year": 2038, "alive": False, "birthdays": False, "country": "Finland", "start_dow": 6}),
    ("husband_surname_first", {"pid": "I0044", "year": 1960, "alive": False, "maiden_name": "spouse_first"}),
    ("husband_surname_last", {"pid": "I0044", "year": 1975, "alive": False, "maiden_name": "spouse_last", "country": "England"}),
    ("ancestors", {"pid": "I0044", "filter": 3, "year": 1900, "alive": False, "include_death_date": True}),
    ("descendants_alive", {"pid": "I0104", "filter": 1, "year": 1955}),
    ("private_excluded", {"pid": "I0044", "year": 1930, "alive": False, "incl_private": False, "country": "Germany"}),
    ("french", {"pid": "I0044", "trans": "fr", "year": 2025, "alive": False, "country": "Canada", "start_dow": 2, "include_death_date": True}),
    ("name_format_texts", {"pid": "I0044", "name_format": 2, "year": 1970, "alive": False, "text1": "Our family", "text2": "", "text3": "Line three", "country": "Sweden", "start_dow": 4}),
]


def _stand_ins():
    from gramps.gen.filters import _genericfilter  # noqa: PLC0415
    import gramps.plugins.drawreport.calendarreport as calendarreport  # noqa: PLC0415

    apply = _genericfilter.GenericFilter.apply

    def sorted_apply(self, db, id_list=None, tupleind=None, user=None, tree=False):
        res = apply(self, db, id_list, tupleind, user, tree)
        return sorted(res) if id_list is not None and tupleind is None else res

    _genericfilter.GenericFilter.apply = sorted_apply
    calendarreport.string_trim = lambda font, text, width, ellipsis="...": text


def holidays():
    from gramps.plugins.lib.libholiday import HolidayTable  # noqa: PLC0415

    table = HolidayTable()
    countries = list(table.get_countries())
    out = {"countries": countries, "years": HOLIDAY_YEARS, "holidays": {}}
    for country in countries:
        per_year = {}
        for year in HOLIDAY_YEARS:
            table.load_holidays(year, country)
            days = []
            for month in range(1, 13):
                for day in range(1, 32):
                    names = table.get_holidays(month, day)
                    if names:
                        days.append([month, day, list(names)])
            per_year[str(year)] = days
        out["holidays"][country] = per_year
    return out


def make_doc(style_sheet, calls):
    from gramps.gen.plug.docgen import BaseDoc, DrawDoc, PaperStyle  # noqa: PLC0415
    from gramps.gen.plug.docgen.paperstyle import PAPER_PORTRAIT  # noqa: PLC0415
    from gramps.gen.plug.report._paper import paper_sizes  # noqa: PLC0415

    state = {"day": None}

    class RecordingDrawDoc(BaseDoc, DrawDoc):
        def open(self, filename):
            pass

        def close(self):
            pass

        def get_usable_height(self):
            return 100000.0

        def start_page(self):
            state["day"] = None
            calls.append(["start_page"])

        def end_page(self):
            calls.append(["end_page"])

        def draw_path(self, *args):
            calls.append(["draw_path"])

        def draw_box(self, style, text, x, y, w, h, mark=None):
            calls.append(["draw_box", style, text, mark_json(mark)])

        def draw_text(self, style, text, x, y, mark=None):
            calls.append(["draw_text", style, text, mark_json(mark), state["day"]])

        def center_text(self, style, text, x, y, mark=None):
            if style == "CAL-Numbers":
                state["day"] = int(text)
            calls.append(["center_text", style, text, mark_json(mark)])

        def draw_line(self, *args):
            pass

        def rotate_text(self, *args):
            calls.append(["rotate_text"])

    a4 = next(p for p in paper_sizes if p.get_name() == "A4")
    return RecordingDrawDoc(style_sheet, PaperStyle(a4, PAPER_PORTRAIT))


def resolve(options, changes):
    """The changes with a country's name replaced by its index in the option's items."""
    out = {}
    for name, value in changes.items():
        if name == "country":
            items = options.menu.get_option_by_name("country").get_items()
            value = next(v for v, d in items if d == value)
        out[name] = value
    return out


def run(db, changes):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.plugins.drawreport.calendarreport import Calendar, CalendarOptions  # noqa: PLC0415

    options = CalendarOptions("calendar", db)
    options.load_previous_values()
    changes = resolve(options, changes)
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    sheet = StyleSheet()
    options.make_default_style(sheet)
    calls = []
    options.handler.doc = make_doc(sheet, calls)
    report = Calendar(db, options, gramps_cli._user())
    report.begin_report()
    report.write_report()
    return {"changes": changes, "calls": calls}


def styles_dump():
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.plugins.drawreport.calendarreport import CalendarOptions  # noqa: PLC0415

    sheet = StyleSheet()
    # `make_default_style` reads nothing of the options.
    CalendarOptions.__new__(CalendarOptions).make_default_style(sheet)
    para = {}
    for name in sheet.get_paragraph_style_names():
        p = sheet.get_paragraph_style(name)
        f = p.get_font()
        para[name] = [f.get_type_face(), f.get_size(), f.get_bold(), f.get_italic(), p.get_alignment(),
                      [p.get_top_border(), p.get_left_border(), p.get_bottom_border(), p.get_right_border()],
                      p.get_first_indent(), p.get_description()]
    draw = {}
    for name in sheet.get_draw_style_names():
        g = sheet.get_draw_style(name)
        draw[name] = [g.get_paragraph_style(), g.get_line_width(), list(g.get_fill_color()), g.get_shadow(), g.get_shadow_space()]
    return {"para": para, "draw": draw}


def options_dump(db):
    from report_fixture import menu_json, option_json  # noqa: PLC0415
    from gramps.plugins.drawreport.calendarreport import CalendarOptions  # noqa: PLC0415

    options = CalendarOptions("calendar", db)
    menu = options.menu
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
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    # Before the report's options, which sort the class's list of countries in place and put "" first.
    holiday_data = holidays()
    _stand_ins()
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()
    data = {
        "options": options_dump(db),
        "styles": styles_dump(),
        "runs": [{"name": name, **run(db, changes)} for name, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    for name, content in [("libholiday.json", holiday_data), ("calendar.json", data)]:
        out = DATA_DIR / name
        out.write_text(dumps(content) + "\n", encoding="utf-8")
        print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


def dumps(value, indent=""):
    """`json.dumps(value, indent=1)`, with each list of scalars (a call, a day's holidays) on one line."""
    def flat(v):
        return not isinstance(v, (list, dict)) or (isinstance(v, list) and all(not isinstance(i, dict) and (not isinstance(i, list) or all(not isinstance(j, (list, dict)) for j in i)) for i in v))

    if flat(value):
        return json.dumps(value, ensure_ascii=False)
    inner = indent + " "
    if isinstance(value, dict):
        items = [f"{inner}{json.dumps(k, ensure_ascii=False)}: {dumps(v, inner)}" for k, v in value.items()]
        return "{\n" + ",\n".join(items) + "\n" + indent + "}" if items else "{}"
    items = [f"{inner}{dumps(v, inner)}" for v in value]
    return "[\n" + ",\n".join(items) + "\n" + indent + "]" if items else "[]"


if __name__ == "__main__":
    main()
