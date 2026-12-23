#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/detdescendantreport.json: Gramps' Detailed Descendant report (stage 8, batch 11) on example.gramps, its menu, and for each option set the calls it makes on a recording `TextDoc` and its plain text (textreport_lib.py).

The photographs' paths start with the repository's root, written `{ROOT}` so that the fixture does not depend on where the repository is.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import compact_dumps, open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

EVERYTHING = {
    "listc_spouses": True,
    "incmates": True,
    "incevents": True,
    "incsources": True,
    "incsrcnotes": True,
    "incattrs": True,
    "incaddresses": True,
    "incnames": True,
    "incpaths": True,
}

OPTION_SETS = [
    ("default", {"pid": "I0044", "gen": 5}),
    ("no_family", {"pid": "I0001"}),
    ("henry_duplicates", {"pid": "I0753"}),
    ("modified_henry", {"pid": "I0753", "numbering": "Modified Henry"}),
    ("daboville", {"pid": "I0753", "numbering": "d'Aboville"}),
    ("record", {"pid": "I0753", "numbering": "Record (Modified Register)"}),
    ("henry_lineage", {"pid": "I0753", "structure": "by lineage"}),
    ("daboville_lineage", {"pid": "I0528", "numbering": "d'Aboville", "structure": "by lineage", "gen": 6}),
    ("record_lineage", {"pid": "I0528", "numbering": "Record (Modified Register)", "structure": "by lineage", "gen": 6}),
    ("modified_henry_many_children", {"pid": "I0062", "numbering": "Modified Henry", "gen": 3}),
    ("generations", {"pid": "I0062", "gen": 2}),
    ("one_generation", {"pid": "I0044", "gen": 1}),
    ("ids", {"pid": "I0044", "inc_id": 1, "gen": 3, "incmates": True}),
    ("no_gender", {"pid": "I0044", "showgender": False, "gen": 3}),
    ("page_breaks", {"pid": "I0053", "pagebbg": True, "pageben": True, "incsources": True, "gen": 3}),
    ("succinct", {"pid": "I0044", "verbose": False, "gen": 3}),
    ("years_only", {"pid": "I0044", "fulldates": False, "gen": 3, "incevents": True, "incaddresses": True}),
    ("no_death_age", {"pid": "I0044", "computeage": False, "gen": 3}),
    ("call_names", {"pid": "I0044", "usecall": True, "gen": 3}),
    ("no_children", {"pid": "I0044", "listc": False, "gen": 3}),
    ("children_spouses", {"pid": "I0478", "listc_spouses": True, "gen": 4}),
    ("mates", {"pid": "I0478", "incmates": True, "gen": 4}),
    ("mate_references", {"pid": "I0753", "incmates": True, "incmateref": True}),
    ("events", {"pid": "I0044", "incevents": True, "gen": 4}),
    ("no_descendant_references", {"pid": "I0753", "desref": False}),
    ("photos", {"pid": "I0106", "incphotos": True, "incmates": True, "gen": 4}),
    ("no_notes", {"pid": "I0044", "incnotes": False, "gen": 3}),
    ("sources", {"pid": "I0053", "incsources": True, "incevents": True, "gen": 4}),
    ("source_notes", {"pid": "I0053", "incsources": True, "incsrcnotes": True, "incmates": True, "gen": 4}),
    ("attributes", {"pid": "I0044", "incattrs": True, "gen": 4}),
    ("attributes_and_events", {"pid": "I0044", "incattrs": True, "incevents": True, "incsources": True, "gen": 4}),
    ("addresses", {"pid": "I0044", "incaddresses": True, "incsources": True, "gen": 4}),
    ("alternative_names", {"pid": "I0107", "incnames": True, "incsources": True, "gen": 4}),
    ("no_succession_sign", {"pid": "I0044", "incssign": False, "gen": 3}),
    ("paths", {"pid": "I0753", "incpaths": True}),
    ("missing_information", {"pid": "I0478", "repplace": True, "repdate": True, "listc_spouses": True, "incmates": True, "gen": 4}),
    ("everything", {"pid": "I0044", "gen": 4, **EVERYTHING}),
    ("everything_succinct", {"pid": "I0106", "gen": 4, "verbose": False, "fulldates": False, **EVERYTHING}),
    ("place_format", {"pid": "I0062", "place_format": 0, "incevents": True, "gen": 2}),
    ("name_format", {"pid": "I0044", "name_format": 2, "gen": 3, "incmates": True}),
    ("date_format", {"pid": "I0044", "date_format": 4, "gen": 3, "incevents": True}),
    ("private_excluded", {"pid": "I0989", "incl_private": False, "gen": 4, **EVERYTHING}),
    ("private_included", {"pid": "I0989", "gen": 4, **EVERYTHING}),
    ("living_excluded", {"pid": "I0044", "living_people": 0, "gen": 4, "incmates": True}),
    ("living_last_name", {"pid": "I0044", "living_people": 1, "years_past_death": 20, "gen": 4, "incmates": True}),
    ("living_replaced", {"pid": "I0044", "living_people": 3, "gen": 4, "incevents": True}),
    ("french", {"pid": "I0044", "trans": "fr", "gen": 4, "inc_id": 1, **EVERYTHING}),
    ("german", {"pid": "I0753", "trans": "de", "numbering": "d'Aboville", **EVERYTHING}),
    ("private_person", {"pid": "I0988", "incl_private": False}),
    ("missing_person", {"pid": "I9999"}),
]


def anonymise(value, root):
    """`value` with the repository's root written `{ROOT}`."""
    if isinstance(value, str):
        return value.replace(root, "{ROOT}")
    if isinstance(value, list):
        return [anonymise(v, root) for v in value]
    if isinstance(value, dict):
        return {k: anonymise(v, root) for k, v in value.items()}
    return value


# The runs whose plain text is kept: the calls are compared for every run, the text AsciiDoc writes from them for a few, to keep the fixture small.
TEXT_RUNS = {"default", "henry_lineage", "record", "everything", "french", "german"}


def main():
    db = open_example()
    from gramps.plugins.textreport.detdescendantreport import (  # noqa: PLC0415
        DetDescendantOptions,
        DetDescendantReport,
    )
    from report_fixture import menu_json  # noqa: PLC0415

    menu = menu_json(DetDescendantOptions("det_descendant_report", db).menu)
    runs = []
    for name, changes in OPTION_SETS:
        run = {"name": name, "changes": changes, **run_text_report(db, DetDescendantReport, DetDescendantOptions, "det_descendant_report", changes)}
        if name not in TEXT_RUNS:
            del run["txt"]
        runs.append(run)
    record = anonymise({"menu": menu, "runs": runs}, str(gramps_cli.ROOT))
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "detdescendantreport.json"
    out.write_text(compact_dumps(record), encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
