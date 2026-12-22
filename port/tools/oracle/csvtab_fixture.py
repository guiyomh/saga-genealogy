#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/csvtab.json: the files Gramps' `CSVTab` (gramps/gen/utils/docgen/csvtab.py) writes, for each CSV dialect of the preferences (`csv.dialect`, `csv.delimiter`), as the bytes of the file, and the name of the file it opens."""

import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

gramps_cli.load()

from gramps.gen.config import config  # noqa: E402
from gramps.gen.const import GRAMPS_LOCALE as glocale  # noqa: E402
from gramps.gen.utils.docgen import CSVTab  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

ROWS = [
    ["one", "two", "three"],
    ['fo"ur', "fi,ve", "six"],
    ["", "tab\there", "semi;colon"],
    ["line\nbreak", "carriage\rreturn", " leading space"],
    ["trailing space ", "'single'", "Élodie Ñúñez 日本"],
    [""],
    [],
    ["#", "a|b", "-"],
]

DIALECTS = [
    ("excel", ","),
    ("excel-tab", ","),
    ("unix", ","),
    (glocale.translation.gettext("Custom"), ";"),
    (glocale.translation.gettext("Custom"), "|"),
]


def write(dialect, delimiter, name):
    config.set("csv.dialect", dialect)
    config.set("csv.delimiter", delimiter)
    with tempfile.TemporaryDirectory() as tmp:
        tab = CSVTab(3)
        tab.open(str(Path(tmp) / name))
        tab.start_page()
        for row in ROWS:
            tab.start_row()
            for cell in row:
                tab.write_cell(cell)
            tab.end_row()
        tab.end_page()
        tab.close()
        written = Path(tab.filename).name
        data = Path(tab.filename).read_bytes()
    return {"dialect": dialect, "delimiter": delimiter, "name": name, "filename": written, "bytes": list(data)}


def main():
    runs = [write(d, delim, "table") for d, delim in DIALECTS]
    runs.append(write("excel", ",", "table.csv"))
    runs.append(write("excel", ",", "table.CSV"))
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "csvtab.json"
    out.write_text(json.dumps({"rows": ROWS, "runs": runs}, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
