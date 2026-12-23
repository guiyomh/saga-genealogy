#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/numberofancestors.json: Gramps' Number of Ancestors report (stage 8, batch 11) on example.gramps, for each option set, as the calls it makes on a recording `TextDoc` and as plain text (textreport_lib.py)."""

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
    ("name_format", {"pid": "I0044", "name_format": 2}),
    ("private_excluded", {"pid": "I0001", "incl_private": False}),
    ("french", {"pid": "I0001", "trans": "fr"}),
    ("german", {"pid": "I0044", "trans": "de"}),
    ("missing_person", {"pid": "I9999"}),
]


def main():
    db = open_example()
    from gramps.plugins.textreport.numberofancestorsreport import (  # noqa: PLC0415
        NumberOfAncestorsOptions,
        NumberOfAncestorsReport,
    )

    runs = [
        {"name": name, "changes": changes, **run_text_report(db, NumberOfAncestorsReport, NumberOfAncestorsOptions, "number_of_ancestors", changes)}
        for name, changes in OPTION_SETS
    ]
    # The same report where the C library's numeric locale is French, the rest staying as above: the percentages of the generations take a comma.
    import locale  # noqa: PLC0415

    locale.setlocale(locale.LC_NUMERIC, "fr_FR.UTF-8")
    comma = [
        {"name": name, "changes": changes, **run_text_report(db, NumberOfAncestorsReport, NumberOfAncestorsOptions, "number_of_ancestors", changes)}
        for name, changes in OPTION_SETS
        if name in ("default", "deep", "no_parents", "french")
    ]
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "numberofancestors.json"
    out.write_text(json.dumps({"runs": runs, "numeric_fr": comma}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
