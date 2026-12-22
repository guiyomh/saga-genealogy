#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/statisticschart.json: the content of Gramps' statistics charts (stage 8).

For each option set, the report runs on example.gramps as the command line runs it (`StatisticsChart`, `write_report`) on A4 portrait, on a document that records its drawing calls without their coordinates: the page starts and ends, each text (`draw_text`, `center_text`: its style, its text and its index mark), each wedge of a pie (`draw_path` and its style) and each box (`draw_box`: a bar of a bar chart or a swatch of a pie's legend, its style). Positions and sizes are not recorded: Saga lays the charts out its own way (`port/plans/etape-8.md`); only the page breaks of a long bar chart follow from them, and the test replays Gramps' arithmetic for A4.

Also `options`: the report's menu, dumped as report_fixture.py dumps menus, then what its handlers change (the centre person's availability, the filters' names).

The report's output does not depend on Python's set or dict order: it counts the values in dicts, then sorts them (`index_items`), and sorts the charts by their heading.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from ancestortree_fixture import mark_json  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

ALL_CHARTS = {
    name: True
    for name in [
        "data_title",
        "data_sname",
        "data_fname",
        "data_gender",
        "data_byear",
        "data_dyear",
        "data_bmonth",
        "data_dmonth",
        "data_bplace",
        "data_dplace",
        "data_mplace",
        "data_mcount",
        "data_fchild",
        "data_lchild",
        "data_ccount",
        "data_mage",
        "data_dage",
        "data_age",
        "data_etypes",
    ]
}

# Option sets: a name, then the options changed from the defaults, in the order they are set (`pid` before `filter`, whose names it changes).
OPTION_SETS = [
    ("default", {}),
    ("all_charts_bars_with_missing", {**ALL_CHARTS, "bar_items": 0, "show_empty_information": True}),
    ("all_charts_pies", {**ALL_CHARTS, "bar_items": 20}),
    ("sort_by_name", {"sortby": 1, "data_sname": True, "data_byear": True, "data_gender": False}),
    ("sort_by_name_reverse", {"sortby": 1, "reverse": True, "data_dyear": True, "data_bplace": True}),
    ("sort_by_count_reverse", {"reverse": True, "data_fname": True, "data_etypes": True, "show_empty_information": True}),
    ("year_range_without_years", {"year_from": 1850, "year_to": 1900, "no_years": True, "data_dage": True, "data_age": True, "data_mage": True}),
    ("year_range_strict", {"year_from": 1900, "year_to": 1950, "data_dmonth": True, "data_dplace": True}),
    ("men", {"gender": 1, "data_title": True, "data_fname": True, "data_mcount": True}),
    ("women_pies", {"gender": 0, "bar_items": 12, "data_fchild": True, "data_lchild": True, "data_mplace": True}),
    ("other_gender", {"gender": 3}),
    ("descendants", {"pid": "I0104", "filter": 1, "data_etypes": True, "data_bplace": True, "data_age": True}),
    ("ancestors_name_format", {"pid": "I0044", "name_format": 2, "filter": 3, "data_sname": True, "data_byear": True}),
    ("living_private_excluded", {"incl_private": False, "living_people": 0, "data_age": True, "data_dage": True, "data_etypes": True}),
    ("living_names_only", {"living_people": 1, "years_past_death": 20, "data_byear": True, "data_age": True, "data_fname": True}),
    ("french", {"trans": "fr", "data_dmonth": True, "data_etypes": True, "data_byear": True, "data_title": True, "data_age": True, "show_empty_information": True}),
]


def make_doc(style_sheet, calls):
    from gramps.gen.plug.docgen import BaseDoc, DrawDoc, PaperStyle  # noqa: PLC0415
    from gramps.gen.plug.docgen.paperstyle import PAPER_PORTRAIT  # noqa: PLC0415
    from gramps.gen.plug.report._paper import paper_sizes  # noqa: PLC0415

    class RecordingDrawDoc(BaseDoc, DrawDoc):
        def open(self, filename):
            pass

        def close(self):
            pass

        def start_page(self):
            calls.append(["start_page"])

        def end_page(self):
            calls.append(["end_page"])

        def draw_path(self, style, path):
            calls.append(["draw_path", style])

        def draw_box(self, style, text, x, y, w, h, mark=None):
            calls.append(["draw_box", style, text])

        def draw_text(self, style, text, x, y, mark=None):
            calls.append(["draw_text", style, text, mark_json(mark)])

        def center_text(self, style, text, x, y, mark=None):
            calls.append(["center_text", style, text, mark_json(mark)])

        def draw_line(self, *args):
            calls.append(["draw_line"])

        def rotate_text(self, *args):
            calls.append(["rotate_text"])

    a4 = next(p for p in paper_sizes if p.get_name() == "A4")
    return RecordingDrawDoc(style_sheet, PaperStyle(a4, PAPER_PORTRAIT))


def run(db, changes):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.plugins.drawreport.statisticschart import StatisticsChart, StatisticsChartOptions  # noqa: PLC0415

    options = StatisticsChartOptions("statistics_chart", db)
    options.load_previous_values()
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    sheet = StyleSheet()
    options.make_default_style(sheet)
    calls = []
    options.handler.doc = make_doc(sheet, calls)
    report = StatisticsChart(db, options, gramps_cli._user())
    report.begin_report()
    report.write_report()
    return {"calls": calls}


def options_dump(db):
    from report_fixture import menu_json, option_json  # noqa: PLC0415
    from gramps.plugins.drawreport.statisticschart import StatisticsChartOptions  # noqa: PLC0415

    options = StatisticsChartOptions("statistics_chart", db)
    menu = options.menu
    initial = menu_json(menu)
    after = {}
    option = menu.get_option_by_name
    avail = lambda name: option(name).get_available()  # noqa: E731
    option("filter").set_value(1)
    after["pid_available_filter_1"] = avail("pid")
    option("filter").set_value(0)
    after["pid_available_filter_0"] = avail("pid")
    option("pid").set_value("I0044")
    after["filter_pid_I0044"] = option_json("filter", option("filter"))
    option("name_format").set_value(2)
    after["filter_name_format_2"] = option_json("filter", option("filter"))
    option("pid").set_value("I9999")
    after["filter_pid_unknown"] = option_json("filter", option("filter"))
    option("living_people").set_value(0)
    after["years_past_death_available_living_0"] = avail("years_past_death")
    return {"initial": initial, "after": after}


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()
    data = {
        "options": options_dump(db),
        "runs": [{"name": name, "changes": changes, **run(db, changes)} for name, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "statisticschart.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
