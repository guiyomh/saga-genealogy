#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/detancestralreport.json: Gramps' Detailed Ancestral report (stage 8, batch 11) on example.gramps.

- `menu`: the options of `DetAncestorOptions`, by category, as `report_fixture.menu_json` dumps them;
- `styles`: its default paragraph styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py).

The images of `incphotos` are files of upstream/example/gramps; their paths are recorded relative to the test's directory (crates/saga-reports), as `../../upstream/...`, so the fixture does not depend on where the repository is.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Every option the report adds; together with the people chosen, they reach every branch of the report.
ALL_ON = {
    "inc_id": True,
    "pagebbg": True,
    "pageben": True,
    "listc_spouses": True,
    "incevents": True,
    "incotherevents": True,
    "incphotos": True,
    "incsources": True,
    "incsrcnotes": True,
    "incattrs": True,
    "incaddresses": True,
    "incnames": True,
    "repplace": True,
    "repdate": True,
}

OPTION_SETS = [
    # I0046: images, notes, alternate names, addresses and attributes among their ancestors.
    ("default", {"pid": "I0046"}),
    ("four_generations", {"pid": "I0001", "gen": 4}),
    ("one_generation", {"pid": "I0027", "gen": 1}),
    # I1271: the same ancestors reached by several lines (cousins married).
    ("duplicates_omitted", {"pid": "I1271"}),
    ("duplicates_kept", {"pid": "I1271", "omitda": False}),
    ("sosa", {"pid": "I0046", "initial_sosa": 5}),
    ("ids", {"pid": "I0046", "inc_id": True}),
    ("page_breaks", {"pid": "I0046", "pagebbg": True, "pageben": True, "incsources": True}),
    ("not_verbose", {"pid": "I0046", "verbose": False}),
    ("years_only", {"pid": "I0046", "fulldates": False, "incaddresses": True, "incevents": True}),
    ("no_age", {"pid": "I0001", "gen": 3, "computeage": False}),
    ("no_duplicate_check", {"pid": "I1271", "omitda": False, "desref": False}),
    ("call_names", {"pid": "I0001", "gen": 3, "usecall": True}),
    ("no_gender", {"pid": "I0046", "showgender": False}),
    ("no_children", {"pid": "I0046", "listc": False}),
    ("children_spouses", {"pid": "I0623", "listc_spouses": True}),
    ("events", {"pid": "I0046", "incevents": True}),
    ("family_events_only", {"pid": "I0001", "gen": 3, "listc": False, "incevents": True}),
    # I1123: a person who is a witness of another's event.
    ("other_events", {"pid": "I1123", "incotherevents": True, "incevents": True}),
    ("no_descendant_reference", {"pid": "I0046", "desref": False}),
    ("photos", {"pid": "I0623", "incphotos": True}),
    ("no_notes", {"pid": "I0046", "incnotes": False}),
    ("sources", {"pid": "I0046", "incsources": True}),
    ("sources_and_notes", {"pid": "I0046", "incsources": True, "incsrcnotes": True, "incevents": True}),
    ("source_notes_without_sources", {"pid": "I0046", "incsrcnotes": True}),
    ("attributes", {"pid": "I0046", "incattrs": True, "incevents": True}),
    ("attributes_sources", {"pid": "I0044", "incattrs": True, "incevents": True, "incsources": True, "living_people": 99}),
    ("addresses", {"pid": "I0046", "incaddresses": True}),
    ("alternate_names", {"pid": "I1123", "incnames": True, "incsources": True}),
    ("blanks", {"pid": "I0001", "gen": 4, "repplace": True, "repdate": True}),
    ("blanks_not_verbose", {"pid": "I1271", "repplace": True, "repdate": True, "verbose": False}),
    ("everything", {"pid": "I0623", **ALL_ON}),
    ("everything_not_verbose", {"pid": "I1123", **ALL_ON, "verbose": False, "fulldates": False}),
    ("several_spouses", {"pid": "I0027", "gen": 3, "listc_spouses": True, "incevents": True}),
    ("name_format", {"pid": "I0046", "name_format": 2}),
    ("place_format", {"pid": "I0046", "place_format": 0, "incevents": True}),
    ("date_format", {"pid": "I0046", "date_format": 4, "incevents": True}),
    ("private_excluded", {"pid": "I0092", "incl_private": False}),
    ("private_included", {"pid": "I0092"}),
    ("living_excluded", {"pid": "I0044", "living_people": 0}),
    ("living_last_name", {"pid": "I0044", "living_people": 1, "years_past_death": 20}),
    ("living_full_name", {"pid": "I0044", "living_people": 2, "incsources": True}),
    ("living_replaced", {"pid": "I0044", "living_people": 3}),
    ("living_included", {"pid": "I0044", "living_people": 99, "incnames": True, "incaddresses": True}),
    ("french", {"pid": "I0046", "trans": "fr", **ALL_ON, "incphotos": False}),
    ("french_not_verbose", {"pid": "I0623", "trans": "fr", "verbose": False, "incevents": True}),
    ("german", {"pid": "I1123", "trans": "de", **ALL_ON, "incphotos": False}),
    ("missing_person", {"pid": "I9999"}),
]


def styles_dump():
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.plugins.textreport.detancestralreport import DetAncestorOptions  # noqa: PLC0415

    sheet = StyleSheet()
    # `make_default_style` reads nothing of the options.
    DetAncestorOptions.__new__(DetAncestorOptions).make_default_style(sheet)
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


def relative_media(value):
    """The recorded calls and text with the paths under upstream/ written from crates/saga-reports."""
    text = json.dumps(value, ensure_ascii=False)
    for upstream in {str(gramps_cli.UPSTREAM), str(gramps_cli.UPSTREAM.resolve())}:
        text = text.replace(upstream + "/", "../../upstream/")
    return json.loads(text)


def main():
    db = open_example()
    from gramps.plugins.textreport.detancestralreport import (  # noqa: PLC0415
        DetAncestorOptions,
        DetAncestorReport,
    )
    from report_fixture import menu_json  # noqa: PLC0415

    runs = [
        {"name": name, "changes": changes, **relative_media(run_text_report(db, DetAncestorReport, DetAncestorOptions, "det_ancestor_report", changes))}
        for name, changes in OPTION_SETS
    ]
    menu = menu_json(DetAncestorOptions("det_ancestor_report", db).menu)
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "detancestralreport.json"
    record = {"menu": menu, "styles": styles_dump(), "runs": runs}
    out.write_text(json.dumps(record, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
