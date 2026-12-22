#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/kinshipreport.json: Gramps' Kinship report (stage 8, batch 11) on example.gramps, for each option set, as the calls it makes on a recording `TextDoc` and as plain text (textreport_lib.py)."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

OPTION_SETS = [
    ("default", {"pid": "I0044"}),
    ("deep", {"pid": "I0001", "maxdescend": 3, "maxascend": 4}),
    ("no_parents", {"pid": "I0000"}),
    ("multiple_marriages", {"pid": "I0027"}),
    ("descendants", {"pid": "I0062", "maxdescend": 4, "maxascend": 1}),
    ("far", {"pid": "I0039", "maxdescend": 8, "maxascend": 10}),
    ("ids", {"pid": "I0044", "incids": True}),
    ("no_spouses", {"pid": "I0044", "incspouses": False}),
    ("no_cousins", {"pid": "I0001", "inccousins": False, "maxascend": 4}),
    ("no_aunts", {"pid": "I0001", "incaunts": False, "maxascend": 4}),
    ("name_format", {"pid": "I0044", "name_format": 2}),
    ("date_format", {"pid": "I0044", "date_format": 4}),
    ("private_excluded", {"pid": "I0989", "incl_private": False}),
    ("private_included", {"pid": "I0989"}),
    ("living_excluded", {"pid": "I0044", "living_people": 0}),
    ("living_full_name", {"pid": "I0044", "living_people": 2}),
    ("french", {"pid": "I0001", "trans": "fr", "maxascend": 3, "maxdescend": 3}),
    ("german", {"pid": "I0044", "trans": "de", "maxascend": 3}),
    ("missing_person", {"pid": "I9999"}),
]


def main():
    db = open_example()
    from gramps.plugins.textreport.kinshipreport import (  # noqa: PLC0415
        KinshipOptions,
        KinshipReport,
    )

    runs = [
        {"name": name, "changes": changes, **run_text_report(db, KinshipReport, KinshipOptions, "kinship_report", changes)}
        for name, changes in OPTION_SETS
    ]
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "kinshipreport.json"
    out.write_text(json.dumps({"runs": runs}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
