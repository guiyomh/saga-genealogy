#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/fanchart.json: the content of Gramps' fan chart (stage 8, batch 6).

For each option set, the report runs on example.gramps as the command line runs it (`FanChart`, `write_report`) on A4 portrait, on a document that records its drawing calls without their coordinates: each wedge drawn (`draw_path` and its style), each text (`rotate_text`: its style, its lines, its angle and its index mark) and the title (`center_text`), with whether Gramps chose its two-line form. Positions, radii and font sizes are not recorded: Saga lays the fan out and fits its text its own way (`port/plans/etape-8.md`).

Also `options`: the report's menu, dumped as report_fixture.py dumps menus.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from ancestortree_fixture import mark_json  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Option sets: a name, then the options changed from the defaults.
OPTION_SETS = [
    ("default", {"pid": "I0044"}),
    ("full_circle", {"pid": "I0001", "circle": 0, "maxgen": 7}),
    ("full_circle_no_flip", {"pid": "I0001", "circle": 0, "maxgen": 4, "flip_text": False}),
    ("half_circle_eight", {"pid": "I0001", "circle": 1, "maxgen": 8}),
    ("overhang", {"pid": "I0044", "circle": 3, "maxgen": 6}),
    ("quarter_circle", {"pid": "I0001", "circle": 2, "maxgen": 8}),
    ("eleven_generations", {"pid": "I0001", "circle": 0, "maxgen": 11, "exclude_title": True}),
    ("white_roundabout_no_empty", {"pid": "I0044", "background": 0, "radial": 1, "draw_empty": False, "maxgen": 6}),
    ("styles_per_generation", {"pid": "I0005", "same_style": False, "maxgen": 6}),
    ("french", {"pid": "I0001", "trans": "fr", "maxgen": 5}),
    ("living_private_excluded", {"pid": "I0044", "living_people": 0, "incl_private": False}),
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

        def draw_box(self, *args):
            calls.append(["draw_box"])

        def draw_text(self, *args):
            calls.append(["draw_text"])

        def center_text(self, style, text, x, y, mark=None):
            calls.append(["center_text", style, text, mark_json(mark)])

        def draw_line(self, *args):
            calls.append(["draw_line"])

        def rotate_text(self, style, text, x, y, angle, mark=None):
            calls.append(["rotate_text", style, list(text), round(angle, 9), mark_json(mark)])

    a4 = next(p for p in paper_sizes if p.get_name() == "A4")
    return RecordingDrawDoc(style_sheet, PaperStyle(a4, PAPER_PORTRAIT))


def run(db, changes):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.plugins.drawreport.fanchart import FanChart, FanChartOptions  # noqa: PLC0415

    options = FanChartOptions("fan_chart", db)
    options.load_previous_values()
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    sheet = StyleSheet()
    options.make_default_style(sheet)
    calls = []
    options.handler.doc = make_doc(sheet, calls)
    report = FanChart(db, options, gramps_cli._user())
    report.begin_report()
    report.write_report()
    # Whether Gramps chose the two-line title, by its own text metrics (`fontscale.py`); Saga measures with the real fonts.
    two_lines = any(c[0] == "center_text" and c[2] != title_one_line(report) for c in calls)
    return {"title_two_lines": two_lines, "calls": calls}


def title_one_line(report):
    p_rn = report.center_person.get_primary_name().get_regular_name()
    return report._("%(generations)d Generation Fan Chart " "for %(person)s") % {
        "generations": report.max_generations,
        "person": p_rn,
    }


def options_dump(db):
    from report_fixture import menu_json  # noqa: PLC0415
    from gramps.plugins.drawreport.fanchart import FanChartOptions  # noqa: PLC0415

    options = FanChartOptions("fan_chart", db)
    return {"initial": menu_json(options.menu)}


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    data = {
        "options": options_dump(db),
        "runs": [{"name": name, "changes": changes, **run(db, changes)} for name, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "fanchart.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
