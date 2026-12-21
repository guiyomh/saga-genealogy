#!/usr/bin/env python3
"""Run gramps/gen/lib/test/date_test.py through gramps_shim, and write its test data to crates/saga-date/tests/data/date_test_tables.json.

Running the Gramps suite first checks that the shim reproduces the environment the tests expect (an English date handler). The data written is the test data of the Gramps file, unchanged: the `date_tests` sets that ParserDateTest displays and parses back, and the `tests` tables of MatchDateTest, DateComparisonTest and AgeTest.
"""

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

ROOT = gramps_shim.ROOT
OUT = ROOT / "crates" / "saga-date" / "tests" / "data" / "date_test_tables.json"
LANG = sys.argv[1] if len(sys.argv) > 1 else "en_US"


def spec(date):
    newyear = date.newyear
    return {
        "quality": date.quality,
        "modifier": date.modifier,
        "calendar": date.calendar,
        "value": list(date.dateval),
        "text": date.text,
        "newyear": list(newyear) if isinstance(newyear, tuple) else newyear,
    }


def cell(value):
    """A table cell: text and booleans as they are, a Date object as {"date": its set() arguments}."""
    if isinstance(value, (str, bool)):
        return value
    return {"date": spec(value)}


def main():
    gramps_shim.load_datehandler_package(LANG)
    gramps_shim._package("gramps.gen.lib.test", gramps_shim.GRAMPS / "gen" / "lib" / "test")
    module = gramps_shim._load("gramps.gen.lib.test.date_test", gramps_shim.GRAMPS / "gen" / "lib" / "test" / "date_test.py")
    result = unittest.TextTestRunner(verbosity=0).run(unittest.defaultTestLoader.loadTestsFromModule(module))
    if not result.wasSuccessful():
        sys.exit(f"date_test.py fails through the shim for {LANG}")
    data = {
        "lang": LANG,
        "date_tests": {name: [spec(d) for d in dates] for name, dates in module.date_tests.items()},
        "MatchDateTest": [[cell(c) for c in t] for t in module.MatchDateTest.tests],
        "DateComparisonTest": [[cell(c) for c in t] for t in module.DateComparisonTest.tests],
        "AgeTest": [[cell(c) for c in t] for t in module.AgeTest.tests],
    }
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"date_test.py passes for {LANG} ({result.testsRun} tests); data written to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
