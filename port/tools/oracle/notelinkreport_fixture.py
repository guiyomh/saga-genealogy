#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/notelinkreport.json: Gramps' Note Link report (stage 8, batch 11) on example.gramps, for each option set, as the calls it makes on a recording `TextDoc` and as plain text (textreport_lib.py)."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

OPTION_SETS = [
    ("default", {}),
]

# (object_class, prop, value) as a note's link gives them, for `SimpleAccess.get_link` and `describe`.
LINKS = [
    ("Person", "gramps_id", "I0044"),
    ("Person", "gramps_id", "I0988"),
    ("Person", "gramps_id", "I9999"),
    ("Person", "handle", "GNUJQCL9MD64AM56OH"),
    ("Person", "handle", "NOSUCHHANDLE"),
    ("person", "GRAMPS_ID", "I0001"),
    ("Family", "gramps_id", "F0001"),
    ("Family", "gramps_id", "F0017"),
    ("Family", "gramps_id", "F0754"),
    ("Event", "gramps_id", "E0001"),
    ("Event", "gramps_id", "E9999"),
    ("Place", "gramps_id", "P0001"),
    ("Place", "gramps_id", "P1435"),
    ("Source", "gramps_id", "S0001"),
    ("Citation", "gramps_id", "C0001"),
    ("Repository", "gramps_id", "R0002"),
    ("Media", "gramps_id", "O0001"),
    ("Note", "gramps_id", "N0001"),
    ("Note", "gramps_id", "N0018"),
    ("Tag", "name", "ToDo"),
    ("Tag", "name", "NoSuchTag"),
    ("Tag", "handle", "NOSUCHHANDLE"),
    ("Foo", "gramps_id", "X0001"),
    ("Person", "name", "Garner"),
]


def main():
    db = open_example()
    from gramps.plugins.textreport.notelinkreport import (  # noqa: PLC0415
        NoteLinkOptions,
        NoteLinkReport,
    )

    from gramps.gen.simple import SimpleAccess  # noqa: PLC0415

    sdb = SimpleAccess(db)
    describe = []
    for link in LINKS:
        try:
            obj = sdb.get_link(*link)
            result = sdb.describe(obj) if obj else None
        except Exception as err:  # noqa: BLE001
            result = {"error": type(err).__name__}
        describe.append({"link": list(link), "result": result})

    runs = [
        {"name": name, "changes": changes, **run_text_report(db, NoteLinkReport, NoteLinkOptions, "notelinkreport", changes)}
        for name, changes in OPTION_SETS
    ]
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "notelinkreport.json"
    out.write_text(json.dumps({"describe": describe, "runs": runs}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
