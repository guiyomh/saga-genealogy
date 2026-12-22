#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/ancestortree.json: the content of Gramps' ancestor tree (stage 8, batch 3).

For each option set, the report runs on example.gramps as the command line runs it (`AncestorTree`, `begin_report`), on a document that draws nothing, and the canvas of `libtreebase` is recorded before any drawing: each box in the canvas' order (its style name, its level `(generation, index, y)`, its text lines, its index number, its index mark, the box it draws a line from), the lines (the boxes they start from and end at), the title and the note. Positions in centimetres are not recorded: Saga lays the tree out its own way (`port/plans/etape-8.md`).

Also `options`: the report's menu, dumped as report_fixture.py dumps menus, and the option values the menu's handlers set.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Option sets: a name, then the options changed from the defaults.
OPTION_SETS = [
    ("default", {"pid": "I0044"}),
    ("other_person", {"pid": "I0001"}),
    ("deep", {"pid": "I0001", "maxgen": 14}),
    ("deep_not_compressed", {"pid": "I0001", "maxgen": 6, "compress_tree": False, "inc_marr": True}),
    ("deep_siblings_index", {"pid": "I0001", "maxgen": 5, "inc_siblings": True, "show_idx": True, "report_title": 1}),
    ("not_compressed_fill", {"pid": "I0044", "maxgen": 4, "compress_tree": False, "fill_out": 2}),
    ("compressed_fill", {"pid": "I0044", "maxgen": 4, "fill_out": 3}),
    ("siblings_marriage", {"pid": "I0044", "maxgen": 4, "inc_siblings": True, "inc_marr": True, "marr_disp": "m. $m (yyyy)"}),
    ("siblings_not_compressed", {"pid": "I0044", "maxgen": 3, "inc_siblings": True, "compress_tree": False}),
    ("index_title", {"pid": "I0044", "maxgen": 5, "show_idx": True, "start_idx": 3, "report_title": 1}),
    ("center_mother_format", {"pid": "I0044", "maxgen": 3, "center_uses": 1}),
    (
        "formats_replace_note",
        {
            "pid": "I0044",
            "maxgen": 4,
            "father_disp": ["$n(L, f)", "$b(yyyy) {$B}", "{$d(yyyy)}"],
            "mother_disp": ["$n", "$i"],
            "replace_list": ["Garner/GARNER", "USA/U.S.A.", "bad"],
            "inc_note": True,
            "note_disp": ["Made by Saga", "$T"],
            "note_place": 2,
            "report_title": 1,
        },
    ),
    ("french", {"pid": "I0001", "maxgen": 3, "trans": "fr", "report_title": 1, "inc_marr": True}),
    ("living_excluded", {"pid": "I0044", "maxgen": 3, "living_people": 0, "incl_private": False}),
    # With one generation and siblings, Gramps fails (`do_sibs`: the centre person has no line); Saga draws the siblings without a line (port/notes.md, M8).
    ("one_generation", {"pid": "I0044", "maxgen": 1}),
]


def mark_json(mark):
    if mark is None:
        return None
    return [mark.key, mark.type, mark.level]


def make_doc(style_sheet):
    from gramps.gen.plug.docgen import BaseDoc, DrawDoc, PaperStyle  # noqa: PLC0415
    from gramps.gen.plug.docgen.paperstyle import PAPER_PORTRAIT  # noqa: PLC0415
    from gramps.gen.plug.report._paper import paper_sizes  # noqa: PLC0415

    class NullDrawDoc(BaseDoc, DrawDoc):
        def open(self, filename):
            pass

        def close(self):
            pass

        def start_page(self):
            pass

        def end_page(self):
            pass

        def draw_path(self, *args):
            pass

        def draw_box(self, *args):
            pass

        def draw_text(self, *args):
            pass

        def center_text(self, *args):
            pass

        def draw_line(self, *args):
            pass

        def rotate_text(self, *args):
            pass

    a4 = next(p for p in paper_sizes if p.get_name() == "A4")
    return NullDrawDoc(style_sheet, PaperStyle(a4, PAPER_PORTRAIT))


def run(db, changes):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.plugins.drawreport.ancestortree import AncestorTree, AncestorTreeOptions  # noqa: PLC0415

    options = AncestorTreeOptions("ancestor_chart", db)
    options.load_previous_values()
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    sheet = StyleSheet()
    options.make_default_style(sheet)
    options.handler.doc = make_doc(sheet)
    report = AncestorTree(db, options, gramps_cli._user())
    report.begin_report()
    canvas = report.canvas
    boxes = canvas.boxes
    index = {id(box): i for i, box in enumerate(boxes)}
    lines = []
    for line in canvas.lines:
        lines.append({"start": [index[id(b)] for b in line.start], "end": [index[id(b)] for b in line.end]})
    out_boxes = []
    for box in boxes:
        out_boxes.append(
            {
                "boxstr": box.boxstr,
                "level": list(box.level),
                "text": list(box.text),
                "idx": getattr(box, "idx", None),
                "mark": mark_json(box._BoxBase__mark),
                "line_to": canvas.lines.index(box.line_to) if box.line_to is not None else None,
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


def options_dump(db):
    from report_fixture import menu_json  # noqa: PLC0415
    from gramps.plugins.drawreport.ancestortree import AncestorTreeOptions  # noqa: PLC0415

    options = AncestorTreeOptions("ancestor_chart", db)
    initial = menu_json(options.menu)
    menu = options.menu
    after = {}
    menu.get_option_by_name("maxgen").set_value(3)
    after["fill_out_items_maxgen_3"] = [[v, d] for v, d in menu.get_option_by_name("fill_out").get_items()]
    menu.get_option_by_name("fill_out").set_value(2)
    menu.get_option_by_name("maxgen").set_value(2)
    after["fill_out_after_maxgen_2"] = [menu.get_option_by_name("fill_out").get_value(), [[v, d] for v, d in menu.get_option_by_name("fill_out").get_items()]]
    menu.get_option_by_name("inc_marr").set_value(True)
    after["marr_disp_available"] = menu.get_option_by_name("marr_disp").get_available()
    menu.get_option_by_name("inc_note").set_value(True)
    after["note_place_available"] = menu.get_option_by_name("note_place").get_available()
    menu.get_option_by_name("show_idx").set_value(True)
    after["start_idx_available"] = menu.get_option_by_name("start_idx").get_available()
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
        "options": options_dump(db),
        "runs": [{"name": name, "changes": changes, **run(db, changes)} for name, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "ancestortree.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
