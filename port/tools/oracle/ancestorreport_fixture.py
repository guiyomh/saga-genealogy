#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/ancestorreport.json: Gramps' Ahnentafel report (stage 8, batch 11) on example.gramps, for each option set, as the calls it makes on a recording `TextDoc` and as plain text (textreport_lib.py)."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

OPTION_SETS = [
    ("default", {"pid": "I0001"}),
    ("deep", {"pid": "I0001", "maxgen": 20}),
    ("generations", {"pid": "I0001", "maxgen": 3}),
    ("one_generation", {"pid": "I0001", "maxgen": 1}),
    ("ids", {"pid": "I0001", "inc_id": 1, "maxgen": 5}),
    ("ids_own_line", {"pid": "I0001", "inc_id": 2, "maxgen": 5}),
    ("page_breaks", {"pid": "I0001", "pagebbg": True, "maxgen": 5}),
    ("name_breaks", {"pid": "I0001", "namebrk": True, "maxgen": 5}),
    ("custom_relations", {"pid": "I0044"}),
    ("adopted_by_mother", {"pid": "I0624"}),
    ("adopted_by_father", {"pid": "I0625"}),
    ("name_format", {"pid": "I0001", "name_format": 2, "maxgen": 5}),
    ("date_format", {"pid": "I0001", "date_format": 4, "maxgen": 5}),
    ("private_excluded", {"pid": "I0001", "incl_private": False, "maxgen": 8}),
    ("living_excluded", {"pid": "I0001", "living_people": 0, "maxgen": 6}),
    ("living_last_name", {"pid": "I0001", "living_people": 1, "years_past_death": 20, "maxgen": 6}),
    ("living_full_name", {"pid": "I0001", "living_people": 2, "maxgen": 6}),
    ("living_replaced", {"pid": "I0001", "living_people": 3, "maxgen": 6}),
    ("french", {"pid": "I0001", "trans": "fr", "inc_id": 1, "maxgen": 6}),
    ("german", {"pid": "I0001", "trans": "de", "maxgen": 6, "pagebbg": True}),
    ("private_person", {"pid": "I0988", "incl_private": False}),
    ("missing_person", {"pid": "I9999"}),
]


def main():
    db = open_example()
    from gramps.plugins.textreport.ancestorreport import (  # noqa: PLC0415
        AncestorOptions,
        AncestorReport,
    )

    runs = [
        {"name": name, "changes": changes, **run_text_report(db, AncestorReport, AncestorOptions, "ancestor_report", changes)}
        for name, changes in OPTION_SETS
    ]
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "ancestorreport.json"
    out.write_text(json.dumps({"runs": runs}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
