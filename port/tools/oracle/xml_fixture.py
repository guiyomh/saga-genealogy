#!/usr/bin/env python3
"""Write crates/saga-xml/tests/data/: what Gramps' XML import and export make of the example and test files of upstream/.

Runs the real Gramps through gramps_cli.py. For each file: a new database, deterministic handles counted from the start, the fixed clock, and the file's modification time set to the fixed clock (the importer uses it as the change time of objects without one). Records, gzip-compressed:
- `NAME.json.gz`: the database dump after the import (`gramps_cli.dump`), with the import's outcome (`result`: "ok" or the error);
- `NAME.gramps.gz`: the uncompressed XML export of that database, when the import succeeded.

The Rust tests (crates/saga-xml/tests/xml_oracle.rs) replay each import and export and compare.
"""

import gzip
import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

gramps_cli.load()

from gramps.gen.utils import id as gramps_id  # noqa: E402

OUT = gramps_cli.ROOT / "crates" / "saga-xml" / "tests" / "data"
UPSTREAM = gramps_cli.UPSTREAM

FILES = [UPSTREAM / "example" / "gramps" / "example.gramps", UPSTREAM / "example" / "gramps" / "data.gramps"]
# data/tests/example.gramps is an older copy of example/gramps/example.gramps.
FILES += sorted(p for p in (UPSTREAM / "data" / "tests").glob("*.gramps") if p.name != "example.gramps")


def name_of(path):
    """`example`, `data`, and `tests-NAME` for the files of data/tests/."""
    stem = path.name[: -len(".gramps")]
    return stem if path.parent.name == "gramps" else f"tests-{stem}"


def write_gz(path, data):
    path.write_bytes(gzip.compress(data, mtime=0))


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for old in OUT.glob("*.gz"):
        old.unlink()
    work = Path(tempfile.mkdtemp(prefix="saga-xml-fixture-"))
    for path in FILES:
        name = name_of(path)
        copy = work / path.name
        shutil.copyfile(path, copy)
        os.utime(copy, (gramps_cli.FIXED_TIME, gramps_cli.FIXED_TIME))
        gramps_id.set_det_id(None, True)
        db = gramps_cli.open_db()
        try:
            gramps_cli.import_file(db, copy)
            result = "ok"
        except Exception as err:  # noqa: BLE001
            result = f"{type(err).__name__}: {err}"
        record = {"result": result, "dump": gramps_cli.dump(db)}
        write_gz(OUT / f"{name}.json.gz", (json.dumps(record, ensure_ascii=False, indent=1) + "\n").encode("utf-8"))
        if result == "ok":
            exported = work / f"{name}.out.gramps"
            if not gramps_cli.export_file(db, exported):
                sys.exit(f"export of {name} failed")
            write_gz(OUT / f"{name}.gramps.gz", exported.read_bytes())
        db.close()
        print(name, result)


if __name__ == "__main__":
    main()
