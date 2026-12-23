#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/tagreport.json: Gramps' Tag Report (stage 8, batch 12a) on example.gramps.

- `menu`: the options of `TagOptions` on example.gramps (its tags `complete` and `ToDo`), and `menu_no_tags` on an empty tree, as `report_fixture.menu_json` dumps them;
- `styles`: its default paragraph styles, and `tables` its table styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py), on example.gramps changed by `change` below;
- `runs_no_tags`: the report on an empty tree, which has no tag to choose.

The example tree tags people, a family, a medium and notes only (`ToDo` on I0044, F0017, O0010, N0009 and N0013; `complete` on I0623). So that every table and branch is reached, `change` adds a tag `Saga` to objects of every kind: people with and without a birth, private, living; families without a father or a mother; events with one person, one family or no participant, with and without a date, one made private; places; a preformatted note and a note made "Html code"; a medium without a date; repositories with and without an e-mail address (one added); sources; citations with and without a date, one made private. The objects tagged `ToDo` and `complete` are not changed.

`GenericFilter.apply` returns its matches in the order of a Python `set`, which changes with each run's hash seed; here they are sorted, as Saga returns them (`port/notes.md`, M8).
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from calendar_fixture import dumps  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# The objects `change` tags `Saga`, by Gramps ID. Also read by crates/saga-reports/tests/tagreport_oracle.rs.
TAGGED = {
    "person": ["I0988", "I0552", "I1777", "I0044"],
    "family": ["F0674", "F0679", "F0100"],
    "event": ["E1656", "E2738", "E2740", "E3407", "E0001", "E0888"],
    "place": ["P0860", "P0001"],
    "note": ["N0014", "N0015"],
    "media": ["O0000"],
    "repository": ["R0002", "R0000", "R0003"],
    "source": ["S0001", "S0002"],
    "citation": ["C0000", "C2845"],
}
PRIVATE = {"event": ["E2738"], "citation": ["C2845"]}
HTML_NOTE = "N0015"
EMAIL_REPOSITORY = "R0000"
EMAIL = "library@example.org"

OPTION_SETS = [
    ("default", {}),  # the first tag by name: complete
    ("saga", {"tag": "Saga"}),
    ("todo", {"tag": "ToDo"}),
    ("private_and_living", {"tag": "Saga", "incl_private": False, "living_people": 1}),
    ("formats", {"tag": "Saga", "name_format": 2, "place_format": 0, "date_format": 4}),
    ("french", {"tag": "Saga", "trans": "fr"}),
    ("german", {"tag": "Saga", "trans": "de", "living_people": 0}),
]


def _stand_ins():
    from gramps.gen.filters import _genericfilter  # noqa: PLC0415

    apply = _genericfilter.GenericFilter.apply

    def sorted_apply(self, db, id_list=None, tupleind=None, user=None, tree=False):
        res = apply(self, db, id_list, tupleind, user, tree)
        return sorted(res) if id_list is not None and tupleind is None else res

    _genericfilter.GenericFilter.apply = sorted_apply


def change(db):
    """Tag `Saga` the objects of `TAGGED`, make those of `PRIVATE` private, `HTML_NOTE` a note of type "Html code" and give `EMAIL_REPOSITORY` an e-mail address."""
    from gramps.gen.db import DbTxn  # noqa: PLC0415
    from gramps.gen.lib import NoteType, Tag, Url, UrlType  # noqa: PLC0415

    with DbTxn("tag", db) as trans:
        tag = Tag()
        tag.set_name("Saga")
        tag.set_priority(2)
        tag_handle = db.add_tag(tag, trans)
        for kind, ids in TAGGED.items():
            get = getattr(db, f"get_{kind}_from_gramps_id")
            commit = getattr(db, f"commit_{kind}")
            for gid in ids:
                obj = get(gid)
                obj.add_tag(tag_handle)
                if gid in PRIVATE.get(kind, []):
                    obj.set_privacy(True)
                if gid == HTML_NOTE:
                    obj.set_type(NoteType(NoteType.HTML_CODE))
                if gid == EMAIL_REPOSITORY:
                    url = Url()
                    url.set_type(UrlType(UrlType.EMAIL))
                    url.set_path(EMAIL)
                    obj.add_url(url)
                commit(obj, trans)


def tables_dump(options_class):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415

    sheet = StyleSheet()
    options_class.__new__(options_class).make_default_style(sheet)
    tables = {}
    for name in sheet.get_table_style_names():
        t = sheet.get_table_style(name)
        tables[name] = [t.get_width(), t.get_columns(), [t.get_column_width(i) for i in range(t.get_columns())]]
    return {"tables": tables, "cells": sorted(sheet.get_cell_style_names())}


def para_styles(options_class):
    """The paragraph styles, as detancestralreport_fixture.styles_dump dumps them."""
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
    return para


def main():
    db = open_example()
    _stand_ins()
    from gramps.plugins.textreport.tagreport import TagOptions, TagReport  # noqa: PLC0415
    from report_fixture import menu_json  # noqa: PLC0415

    menu = menu_json(TagOptions("tag_report", db).menu)
    empty = gramps_cli.open_db()
    empty.db_name = "Example"
    menu_no_tags = menu_json(TagOptions("tag_report", empty).menu)
    runs_no_tags = [{"name": "no_tags", "changes": {}, **run_text_report(empty, TagReport, TagOptions, "tag_report", {})}]

    change(db)
    runs = [
        {"name": name, "changes": changes, **run_text_report(db, TagReport, TagOptions, "tag_report", changes)}
        for name, changes in OPTION_SETS
    ]
    record = {
        "tagged": TAGGED,
        "private": PRIVATE,
        "html_note": HTML_NOTE,
        "email_repository": [EMAIL_REPOSITORY, EMAIL],
        "menu": menu,
        "menu_no_tags": menu_no_tags,
        "styles": para_styles(TagOptions),
        **tables_dump(TagOptions),
        "runs": runs,
        "runs_no_tags": runs_no_tags,
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "tagreport.json"
    out.write_text(dumps(record) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
