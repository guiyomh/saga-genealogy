#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/timeline.json: the content of Gramps' timeline chart (stage 8).

For each option set, the report runs on example.gramps as the command line runs it (`TimeLine`, `write_report`) on A4 portrait, on a document that records its drawing calls without their coordinates: the titles and year labels (`center_text`: style, text, index mark), each name (`draw_text`), the six grid lines (`draw_line` "TLG-grid", with the column they are on), the birth and death markers (`draw_path` "TLG-line" and "TLG-solid") and the life line (`draw_line` "open"), and the pages. Where Gramps places a label, a marker or a line on the time axis, the position is turned back into the year it stands for, which is the content: Saga lays out its own time axis (`port/plans/etape-8.md`). `rows_per_page` is how many people Gramps fits on a page, a matter of layout the test takes as given.

Run with the oracle's Python environment, which has PyICU (`just oracle-venv`): the sort by name or birth date uses ICU collation keys, as Gramps does for its users.

Python's set order: `GenericFilter.apply` returns its matches in the order of a Python `set` of handles, which changes with each run's hash seed, and the people's order follows it where two sort keys are equal. Here the matches are sorted, as Saga returns them (`port/notes.md`, M8).

Also `options`: the report's menu, dumped as report_fixture.py dumps menus, then what its handlers change.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from ancestortree_fixture import mark_json  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Option sets: a name, then the options changed from the defaults, in the order they are set (`pid` before `filter`, whose names it changes).
OPTION_SETS = [
    ("entire_database", {}),
    ("descendants", {"pid": "I0104", "filter": 1}),
    ("descendants_by_name", {"pid": "I0104", "filter": 1, "sortby": 1}),
    ("descendant_families", {"pid": "I0104", "filter": 2}),
    ("ancestors", {"pid": "I0044", "filter": 3}),
    ("common_ancestor_by_name", {"pid": "I0044", "filter": 4, "sortby": 1}),
    ("no_dates", {"pid": "I1505", "filter": 1}),
    ("year_zero_only", {"pid": "I1370", "filter": 1}),
    ("living_names_only", {"pid": "I0104", "filter": 1, "living_people": 1, "years_past_death": 20}),
    ("private_living_excluded", {"pid": "I0044", "filter": 3, "incl_private": False, "living_people": 0}),
    ("living_person_excluded", {"pid": "I0044", "filter": 1, "living_people": 0}),
    ("name_format", {"pid": "I0104", "filter": 1, "name_format": 2}),
    ("french", {"pid": "I0044", "filter": 3, "trans": "fr", "sortby": 1}),
]

# `w05` of `generate_timeline`: the half width of a marker, by which the life line stops short of it.
W05 = 0.05


def _stand_ins():
    """The filter's matches, sorted."""
    from gramps.gen.filters import _genericfilter  # noqa: PLC0415

    apply = _genericfilter.GenericFilter.apply

    def sorted_apply(self, db, id_list=None, tupleind=None, user=None, tree=False):
        res = apply(self, db, id_list, tupleind, user, tree)
        return sorted(res) if id_list is not None and tupleind is None else res

    _genericfilter.GenericFilter.apply = sorted_apply


def make_doc(style_sheet, calls, grid):
    from gramps.gen.plug.docgen import BaseDoc, DrawDoc, PaperStyle  # noqa: PLC0415
    from gramps.gen.plug.docgen.paperstyle import PAPER_PORTRAIT  # noqa: PLC0415
    from gramps.gen.plug.report._paper import paper_sizes  # noqa: PLC0415

    def year(x):
        """The year at `x` on the axis of the current grid."""
        low, high, start, stop = grid["low"], grid["high"], grid["start"], grid["stop"]
        value = low + (x - start) / (stop - start) * (high - low)
        if abs(value - round(value)) < 1e-6:
            return round(value)
        return round(value, 6)

    def column(x):
        value = (x - grid["start"]) / (grid["stop"] - grid["start"]) * 5
        assert abs(value - round(value)) < 1e-9, value
        return round(value)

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
            calls.append(["draw_path", style, year(path[0][0])])

        def draw_box(self, *args):
            calls.append(["draw_box"])

        def draw_text(self, style, text, x, y, mark=None):
            calls.append(["draw_text", style, text, mark_json(mark)])

        def center_text(self, style, text, x, y, mark=None):
            call = ["center_text", style, text, mark_json(mark)]
            if style == "TLG-label" and grid["low"] is not None:
                call.append(year(x))
            calls.append(call)

        def draw_line(self, style, x1, y1, x2, y2):
            if style == "TLG-grid":
                calls.append(["draw_line", style, column(x1)])
            else:
                calls.append(["draw_line", style, year(x1 - W05), year(x2 + W05)])

        def rotate_text(self, *args):
            calls.append(["rotate_text"])

    a4 = next(p for p in paper_sizes if p.get_name() == "A4")
    return RecordingDrawDoc(style_sheet, PaperStyle(a4, PAPER_PORTRAIT))


def make_options(db):
    from gramps.plugins.drawreport.timeline import TimeLineOptions  # noqa: PLC0415

    return TimeLineOptions("timeline", db)


def run(db, changes):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.plugins.drawreport.timeline import TimeLine  # noqa: PLC0415

    options = make_options(db)
    options.load_previous_values()
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    sheet = StyleSheet()
    options.make_default_style(sheet)
    calls = []
    grid = {"low": None, "high": None, "start": 0.0, "stop": 1.0}
    options.handler.doc = make_doc(sheet, calls, grid)
    report = TimeLine(db, options, gramps_cli._user())
    build_grid = report.build_grid

    def recording_build_grid(year_low, year_high, start_pos, stop_pos, toc=False):
        grid.update(low=year_low, high=year_high, start=start_pos, stop=stop_pos)
        build_grid(year_low, year_high, start_pos, stop_pos, toc)

    report.build_grid = recording_build_grid
    report.begin_report()
    report.write_report()
    pages = [[]]
    for call in calls:
        if call[0] == "end_page":
            pages.append([])
        elif call[0] == "draw_text":
            pages[-1].append(call)
    rows_per_page = len(pages[0]) if len(pages) > 2 else None
    return {"rows_per_page": rows_per_page, "calls": calls}


def options_dump(db):
    from report_fixture import menu_json, option_json  # noqa: PLC0415

    options = make_options(db)
    menu = options.menu
    initial = menu_json(menu)
    after = {}
    option = menu.get_option_by_name
    avail = lambda name: option(name).get_available()  # noqa: E731
    option("filter").set_value(1)
    after["pid_available_filter_1"] = avail("pid")
    option("filter").set_value(0)
    after["pid_available_filter_0"] = avail("pid")
    option("filter").set_value(4)
    after["pid_available_filter_4"] = avail("pid")
    option("pid").set_value("I0044")
    after["filter_pid_I0044"] = option_json("filter", option("filter"))
    option("name_format").set_value(2)
    after["filter_name_format_2"] = option_json("filter", option("filter"))
    option("pid").set_value("I9999")
    after["filter_pid_unknown"] = option_json("filter", option("filter"))
    option("living_people").set_value(0)
    after["years_past_death_available_living_0"] = avail("years_past_death")
    return {"initial": initial, "after": after}


def dumps(data):
    """JSON with one drawing call per line."""
    calls = [run_.pop("calls") for run_ in data["runs"]]
    for run_ in data["runs"]:
        run_["calls"] = "@CALLS@"
    text = json.dumps(data, ensure_ascii=False, indent=1)
    for run_calls in calls:
        lines = ",\n   ".join(json.dumps(call, ensure_ascii=False) for call in run_calls)
        text = text.replace('"@CALLS@"', "[\n   " + lines + "\n  ]" if run_calls else "[]", 1)
    return text + "\n"


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    from gramps.gen.utils.grampslocale import HAVE_ICU  # noqa: PLC0415

    assert HAVE_ICU, "run with the oracle's environment, which has PyICU"
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    _stand_ins()
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()
    data = {
        "options": options_dump(db),
        "runs": [{"name": name, "changes": changes, **run(db, changes)} for name, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "timeline.json"
    out.write_text(dumps(data), encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
