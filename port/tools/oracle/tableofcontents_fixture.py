#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/tableofcontents.json: Gramps' Table Of Contents (gramps/plugins/textreport/tableofcontents.py, stage 8, batch 12b).

- `menu`: the options of `TableOfContentsOptions`, as `report_fixture.menu_json` dumps them;
- `styles`: its default paragraph, table and cell styles, which the document reads when it writes the table of contents (`cairodoc.write_toc`);
- `runs`: for each translation, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py). The recording document records the title the report sets as an attribute of the document (`doc.toc_title`).

The translation option lists the languages sorted with ICU, so the fixture runs in the oracle's PyICU environment (`just oracle-venv`).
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
    ("french", {"trans": "fr"}),
    ("german", {"trans": "de"}),
]


def main():
    db = open_example()
    from gramps.plugins.textreport.tableofcontents import TableOfContents, TableOfContentsOptions  # noqa: PLC0415
    from report_fixture import menu_json  # noqa: PLC0415

    name = "table_of_contents"
    runs = [{"name": n, "changes": c, **run_text_report(db, TableOfContents, TableOfContentsOptions, name, c)} for n, c in OPTION_SETS]
    record = {"menu": menu_json(TableOfContentsOptions(name, db).menu), "styles": styles_json(TableOfContentsOptions), "runs": runs}
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "tableofcontents.json"
    text = compact_dumps(record)
    assert json.loads(text) == record
    out.write_text(text, encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
