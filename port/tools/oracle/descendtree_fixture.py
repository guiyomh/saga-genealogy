#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/descendtree.json: the content of Gramps' descendant tree and family descendant tree (stage 8, batch 5).

For each option set, the report runs on example.gramps as the command line runs it (`DescendTree`, `begin_report`), on a document that draws nothing, and the canvas of `libtreebase` is recorded once `MakeReport` has run: each box in the canvas' order (its style name, its level `(generation, spouse level)`, its text lines, its index mark, the line it draws), the lines (the boxes they start from and end at; `null` for the placeholder box of a family without children), the title and the note. Positions in centimetres are not recorded: Saga lays the tree out its own way (`port/plans/etape-8.md`).

Gramps 6.0.8 runs these reports under a wrong name: `MenuReportOptions` names the options after the report and the tree ("descend_chart Example"), and `DescendTreeOptions` and `GuiConnect` compare that name with "descend_chart", so the person chart always runs as the family chart (its "Report for" is a family). Saga keeps the report's id (`port/notes.md`, M8); the fixture gives Gramps the id too, through `options_class`.

Also `options`: the menus of both reports, dumped as report_fixture.py dumps menus, and the option values the menus' handlers set.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from ancestortree_fixture import make_doc, mark_json  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Option sets: a name, the report, then the options changed from the defaults (in order: a handler may change the choices of a later option).
OPTION_SETS = [
    ("person_default", "descend_chart", {"pid": "I0044", "maxgen": 4}),
    ("person_all", "descend_chart", {"pid": "I0044"}),
    ("person_parents_title", "descend_chart", {"pid": "I0044", "maxgen": 3, "show_parents": True, "report_title": 1}),
    ("person_no_marriage_box", "descend_chart", {"pid": "I0044", "maxgen": 3, "inc_marr": False, "bolddirect": False}),
    ("person_no_spouses", "descend_chart", {"pid": "I0044", "maxgen": 3, "maxspouse": 0}),
    ("person_two_marriages", "descend_chart", {"pid": "I0053", "maxgen": 3, "maxspouse": 2, "report_title": 1}),
    ("person_two_marriages_parents", "descend_chart", {"pid": "I0053", "maxgen": 2, "show_parents": True, "inc_marr": False}),
    ("person_other", "descend_chart", {"pid": "I0097", "maxgen": 3, "show_parents": True, "maxspouse": 3}),
    ("person_one_generation", "descend_chart", {"pid": "I0044", "maxgen": 1}),
    (
        "person_formats_replace_note",
        "descend_chart",
        {
            "pid": "I0044",
            "maxgen": 3,
            "descend_disp": ["$n(L, f)", "$b(yyyy) {$B}", "{$d(yyyy)}"],
            "spouse_disp": ["$n", "$i"],
            "marr_disp": "m. $m (yyyy)",
            "replace_list": ["Garner/GARNER", "USA/U.S.A.", "bad"],
            "inc_note": True,
            "note_disp": ["Made by Saga", "$T"],
            "note_place": 3,
        },
    ),
    ("person_french", "descend_chart", {"pid": "I0001", "maxgen": 3, "trans": "fr", "report_title": 1}),
    ("person_living_excluded", "descend_chart", {"pid": "I0044", "maxgen": 3, "living_people": 0, "incl_private": False}),
    ("family_default", "family_descend_chart", {"pid": "F0017", "maxgen": 3}),
    ("family_parents_cousins", "family_descend_chart", {"pid": "F0017", "maxgen": 3, "show_parents": True, "report_title": 3}),
    ("family_title_family", "family_descend_chart", {"pid": "F0011", "maxgen": 3, "report_title": 2, "inc_marr": False}),
    ("family_title_descendants", "family_descend_chart", {"pid": "F0001", "maxgen": 3, "show_parents": True, "report_title": 1}),
    ("family_no_children", "family_descend_chart", {"pid": "F0487", "show_parents": True, "report_title": 1}),
    ("family_no_children_alone", "family_descend_chart", {"pid": "F0559", "maxspouse": 0}),
    ("family_second_marriage", "family_descend_chart", {"pid": "F0374", "maxgen": 3, "show_parents": True, "maxspouse": 2}),
    ("family_french", "family_descend_chart", {"pid": "F0012", "maxgen": 3, "trans": "fr", "report_title": 2}),
]


def options_class():
    """`DescendTreeOptions` whose `name` reads as the report's id, the name Gramps compares it with."""
    from gramps.plugins.drawreport.descendtree import DescendTreeOptions  # noqa: PLC0415

    class Options(DescendTreeOptions):
        @property
        def name(self):
            return self._name.split(" ")[0]

        @name.setter
        def name(self, value):
            self._name = value

    return Options


def run(db, report_name, changes):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.plugins.drawreport.descendtree import DescendTree  # noqa: PLC0415

    options = options_class()(report_name, db)
    options.load_previous_values()
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    sheet = StyleSheet()
    options.make_default_style(sheet)
    options.handler.doc = make_doc(sheet)
    report = DescendTree(db, options, gramps_cli._user())
    report.begin_report()
    canvas = report.canvas
    boxes = canvas.boxes
    index = {id(box): i for i, box in enumerate(boxes)}
    lines = []
    seen = {}
    for box in boxes:
        line = box.line_to
        if line is not None and id(line) not in seen:
            seen[id(line)] = len(lines)
            lines.append({"start": [index.get(id(b)) for b in line.start], "end": [index.get(id(b)) for b in line.end]})
    out_boxes = []
    for box in boxes:
        out_boxes.append(
            {
                "boxstr": box.boxstr,
                "level": list(box.level),
                "text": list(box.text),
                "mark": mark_json(box._BoxBase__mark),
                "line_to": seen[id(box.line_to)] if box.line_to is not None else None,
            }
        )
    title = canvas.title
    note = canvas.note
    return {
        "boxes": out_boxes,
        "lines": lines,
        "title": {"class": type(title).__name__, "text": title.text, "mark_text": title.mark_text},
        "note": None if note is None else {"text": list(note.text), "place": note.value},
    }


def options_dump(db, report_name):
    from report_fixture import menu_json  # noqa: PLC0415

    options = options_class()(report_name, db)
    initial = menu_json(options.menu)
    menu = options.menu
    after = {}
    menu.get_option_by_name("show_parents").set_value(True)
    after["title_items_parents"] = [[v, d] for v, d in menu.get_option_by_name("report_title").get_items()]
    menu.get_option_by_name("inc_marr").set_value(False)
    after["marr_disp_available"] = menu.get_option_by_name("marr_disp").get_available()
    menu.get_option_by_name("inc_note").set_value(True)
    after["note_place_available"] = menu.get_option_by_name("note_place").get_available()
    menu.get_option_by_name("scale_tree").set_value(2)
    after["inc_blank_available_scale_2"] = menu.get_option_by_name("inc_blank").get_available()
    menu.get_option_by_name("scale_tree").set_value(0)
    menu.get_option_by_name("resize_page").set_value(True)
    after["inc_blank_available_resize"] = menu.get_option_by_name("inc_blank").get_available()
    return {"initial": initial, "after": after}


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()
    data = {
        "options": {name: options_dump(db, name) for name in ("descend_chart", "family_descend_chart")},
        "runs": [{"name": name, "report": report, "changes": changes, **run(db, report, changes)} for name, report, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "descendtree.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
