#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/descendreport.json: Gramps' Descendant report (stage 8, batch 11) on example.gramps, for each option set, as the calls it makes on a recording `TextDoc` and as plain text (textreport_lib.py)."""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

OPTION_SETS = [
    ("default", {"pid": "I0062"}),
    ("no_family", {"pid": "I0001"}),
    ("no_dups", {"pid": "I0062", "dups": False, "gen": 6}),
    ("daboville", {"pid": "I0062", "numbering": "d'Aboville", "gen": 6}),
    ("henry", {"pid": "I0032", "numbering": "Henry"}),
    ("modified_henry", {"pid": "I0032", "numbering": "Modified Henry"}),
    ("henry_no_dups", {"pid": "I0062", "numbering": "Henry", "dups": False, "gen": 6}),
    ("villiers", {"pid": "I0062", "numbering": "de Villiers/Pama", "gen": 6}),
    ("meurgey", {"pid": "I0062", "numbering": "Meurgey de Tupigny", "gen": 6}),
    ("meurgey_no_dups", {"pid": "I0063", "numbering": "Meurgey de Tupigny", "dups": False, "gen": 6}),
    ("generations", {"pid": "I0056", "gen": 3}),
    ("one_generation", {"pid": "I0027", "gen": 1}),
    ("ids", {"pid": "I0027", "inc_id": 1, "gen": 4}),
    ("no_gender", {"pid": "I0027", "showgender": False, "gen": 4}),
    ("marriages", {"pid": "I0056", "marrs": True, "gen": 4}),
    ("divorces", {"pid": "I0769", "divs": True, "marrs": True, "gen": 4}),
    ("no_lifespan", {"pid": "I0729", "lifespan": False, "gen": 5}),
    ("unknown_spouses", {"pid": "I1214", "gen": 5}),
    ("place_format", {"pid": "I0056", "place_format": 0, "marrs": True, "gen": 3}),
    ("name_format", {"pid": "I0027", "name_format": 2, "gen": 4}),
    ("date_format", {"pid": "I0027", "date_format": 4, "gen": 4}),
    ("private_excluded", {"pid": "I0989", "incl_private": False}),
    ("private_included", {"pid": "I0989"}),
    ("living_excluded", {"pid": "I0044", "living_people": 0}),
    ("living_last_name", {"pid": "I0044", "living_people": 1, "years_past_death": 20, "gen": 4}),
    ("living_replaced", {"pid": "I0044", "living_people": 3, "gen": 4}),
    ("french", {"pid": "I0027", "trans": "fr", "marrs": True, "divs": True, "inc_id": 1, "gen": 5}),
    ("german", {"pid": "I0056", "trans": "de", "gen": 3, "numbering": "Henry"}),
    ("private_person", {"pid": "I0988", "incl_private": False}),
    ("missing_person", {"pid": "I9999"}),
]


def main():
    db = open_example()
    from gramps.plugins.textreport.descendreport import (  # noqa: PLC0415
        DescendantOptions,
        DescendantReport,
    )

    runs = [
        {"name": name, "changes": changes, **run_text_report(db, DescendantReport, DescendantOptions, "descend_report", changes)}
        for name, changes in OPTION_SETS
    ]
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "descendreport.json"
    out.write_text(json.dumps({"runs": runs}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
