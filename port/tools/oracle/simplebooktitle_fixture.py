#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/simplebooktitle.json: Gramps' Title Page (gramps/plugins/textreport/simplebooktitle.py, stage 8, batch 12b) on example.gramps.

- `menu`: the options of `SimpleBookTitleOptions`, as `report_fixture.menu_json` dumps them (the footer holds the year of the fixed clock and the tree's researcher);
- `styles`: its default paragraph, table and cell styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py);
- `runs_fit`: an image of size 0, fitted to the page. Gramps reads the page's size from `DrawDoc.get_usable_width` and `get_usable_height`, which its PDF document has and its plain text and recording documents lack; the recording document here is given them, and only its calls are recorded;
- `runs_missing`: an image whose file does not exist (the tree's media path names no directory), with the warnings the report gives.

The report has no translation option: its texts are the user's. The images are files of upstream/example/gramps; their paths are recorded relative to crates/saga-reports, as `../../upstream/...`.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import compact_dumps, open_example, recorded_warnings, run_recorded_report, run_text_report, styles_json  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

OPTION_SETS = [
    ("default", {}),
    ("texts", {"title": "Généalogie de la famille Garner", "subtitle": "Stammbaum der Familie Garner — 1600–2000", "footer": ""}),
    ("image", {"imgid": "O0010", "imgsize": 5.5}),
    ("image_small", {"imgid": "O0008", "imgsize": 0.1}),
]

FIT_SETS = [
    ("image_fit", {"imgid": "O0010"}),
]

MISSING_SETS = [
    ("image_missing", {"imgid": "O0010", "imgsize": 3}),
]


def relative_media(value):
    """The recorded calls and text with the paths under upstream/ written from crates/saga-reports."""
    text = json.dumps(value, ensure_ascii=False)
    for upstream in {str(gramps_cli.UPSTREAM), str(gramps_cli.UPSTREAM.resolve())}:
        text = text.replace(upstream + "/", "../../upstream/")
    return json.loads(text)


def main():
    db = open_example()
    from gramps.gen.plug.docgen import DrawDoc  # noqa: PLC0415
    from gramps.plugins.textreport.simplebooktitle import SimpleBookTitle, SimpleBookTitleOptions  # noqa: PLC0415
    from recording_doc import RecordingTextDoc  # noqa: PLC0415
    from report_fixture import menu_json  # noqa: PLC0415

    class PagedRecordingTextDoc(RecordingTextDoc):
        """A recording document with the page size of `DrawDoc`, as Gramps' PDF document has it."""

        get_usable_width = DrawDoc.get_usable_width
        get_usable_height = DrawDoc.get_usable_height

    name = "simple_book_title"
    runs = [{"name": n, "changes": c, **relative_media(run_text_report(db, SimpleBookTitle, SimpleBookTitleOptions, name, c))} for n, c in OPTION_SETS]
    runs_fit = [{"name": n, "changes": c, **relative_media(run_recorded_report(db, SimpleBookTitle, SimpleBookTitleOptions, name, c, PagedRecordingTextDoc))} for n, c in FIT_SETS]
    record = {"menu": menu_json(SimpleBookTitleOptions(name, db).menu), "styles": styles_json(SimpleBookTitleOptions), "runs": runs, "runs_fit": runs_fit}

    db.set_mediapath("/nonexistent-saga-media")
    runs_missing = []
    for n, c in MISSING_SETS:
        warnings = recorded_warnings()
        run = run_text_report(db, SimpleBookTitle, SimpleBookTitleOptions, name, c)
        runs_missing.append({"name": n, "changes": c, **run, "warnings": warnings})
    record["runs_missing"] = runs_missing

    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "simplebooktitle.json"
    text = compact_dumps(record)
    assert json.loads(text) == record
    out.write_text(text, encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
