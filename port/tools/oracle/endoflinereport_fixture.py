#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/endoflinereport.json: Gramps' End of Line report (stage 8, batch 11) on example.gramps, for each option set, as the calls it makes on a recording `TextDoc` and as plain text (textreport_lib.py)."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

OPTION_SETS = [
    ("default", {"pid": "I0044"}),
    ("deep", {"pid": "I0001"}),
    ("no_parents", {"pid": "I0000"}),
    ("private_parent", {"pid": "I0092", "incl_private": False}),
    ("name_format", {"pid": "I0044", "name_format": 2}),
    ("date_format", {"pid": "I0044", "date_format": 4}),
    ("private_included", {"pid": "I0092"}),
    ("private_person", {"pid": "I0988", "incl_private": False}),
    ("living_excluded", {"pid": "I0001", "living_people": 0}),
    ("living_last_name", {"pid": "I0039", "living_people": 1}),
    ("french", {"pid": "I0039", "trans": "fr"}),
    ("german", {"pid": "I0044", "trans": "de"}),
    ("missing_person", {"pid": "I9999"}),
]


def main():
    db = open_example()
    from gramps.plugins.textreport.endoflinereport import (  # noqa: PLC0415
        EndOfLineOptions,
        EndOfLineReport,
    )

    runs = [
        {"name": name, "changes": changes, **run_text_report(db, EndOfLineReport, EndOfLineOptions, "endofline_report", changes)}
        for name, changes in OPTION_SETS
    ]
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "endoflinereport.json"
    out.write_text(json.dumps({"runs": runs}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
