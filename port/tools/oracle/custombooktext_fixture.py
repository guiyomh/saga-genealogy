#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/custombooktext.json: Gramps' Custom Text (gramps/plugins/textreport/custombooktext.py, stage 8, batch 12b).

- `menu`: the options of `CustomTextOptions`, as `report_fixture.menu_json` dumps them;
- `styles`: its default paragraph, table and cell styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py): the three texts empty, each text alone giving the mark of the table of contents, texts of several lines in French and German.

The report reads nothing of the tree and has no translation option: its texts are the user's.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import compact_dumps, open_example, run_text_report, styles_json  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

OPTION_SETS = [
    ("default", {}),
    ("top", {"top": ["Préface", "Avant-propos de l'auteur"], "mid": ["Milieu"], "bot": ["Fin", "", "Ende"]}),
    ("middle_first", {"mid": ["Über diese Chronik", "Zweite Zeile"], "bot": ["Schluss"]}),
    ("bottom_first", {"top": [""], "mid": ["", "second line"], "bot": ["Remerciements"]}),
]


def main():
    db = open_example()
    from gramps.plugins.textreport.custombooktext import CustomText, CustomTextOptions  # noqa: PLC0415
    from report_fixture import menu_json  # noqa: PLC0415

    name = "custom_text"
    runs = [{"name": n, "changes": c, **run_text_report(db, CustomText, CustomTextOptions, name, c)} for n, c in OPTION_SETS]
    record = {"menu": menu_json(CustomTextOptions(name, db).menu), "styles": styles_json(CustomTextOptions), "runs": runs}
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "custombooktext.json"
    text = compact_dumps(record)
    assert json.loads(text) == record
    out.write_text(text, encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
