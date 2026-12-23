#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/summary.json and summary_missing.json: Gramps' Database Summary report (stage 8, batch 12) on example.gramps, for each option set, as the calls it makes on a recording `TextDoc` and as plain text (textreport_lib.py). In `summary_missing.json` the tree's media path names a directory that does not exist, so every media file is missing."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

OPTION_SETS = [
    ("default", {}),
    ("private_excluded", {"incl_private": False}),
    ("living_excluded", {"living_people": 0}),
    ("living_replaced", {"living_people": 3, "years_past_death": 20}),
    ("french", {"trans": "fr"}),
    ("german", {"trans": "de", "incl_private": False}),
]

MISSING_SETS = [
    ("default", {}),
    ("french", {"trans": "fr"}),
]


def runs(db, sets):
    from gramps.plugins.textreport.summary import SummaryOptions, SummaryReport  # noqa: PLC0415

    return [
        {"name": name, "changes": changes, **run_text_report(db, SummaryReport, SummaryOptions, "summary", changes)}
        for name, changes in sets
    ]


def write(name, data):
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / name
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


def main():
    db = open_example()
    write("summary.json", {"runs": runs(db, OPTION_SETS)})
    db.set_mediapath("/nonexistent-saga-media")
    write("summary_missing.json", {"runs": runs(db, MISSING_SETS)})


if __name__ == "__main__":
    main()
