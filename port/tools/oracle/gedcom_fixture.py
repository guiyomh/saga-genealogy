#!/usr/bin/env python3
"""Write crates/saga-gedcom/tests/data/gedcom/*.json: what Gramps makes of its GEDCOM and GeneWeb test files.

Runs the real Gramps through gramps_cli.py, with deterministic handles (reset before each file) and a fixed clock. For each file of `upstream/example/gedcom/` and `upstream/data/tests/` (`*.ged`, `*.gw`), records:
- `result`: what `importData` returned (`None` when it failed);
- `report`: the message and the error text the importer gave `user.info`, and the errors it gave `user.notify_error`;
- `dump`: the database after the import;
- `export`: the database exported back to GEDCOM.

The repository's absolute path becomes `$ROOT`, the default media directory (which depends on the machine) `$MEDIA`, so the data do not depend on where the repository is. Python's `mimetypes` reads only its own defaults, as Saga does, not the system's files.

The Rust tests import each file with the same deterministic handles and clock, and compare.

`gedcom_fixture.py FILE... --out DIR` records other files (a real tree kept in `private/`) in DIR, outside the repository; `SAGA_GEDCOM_FIXTURES=DIR cargo test -p saga-gedcom --test gedcom_oracle` then compares them (`just compare-gedcom FILE`).
"""

import json
import mimetypes
import sys
import tempfile
from pathlib import Path

ARGS = sys.argv[1:]  # read before Gramps loads, which resets sys.argv

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

mimetypes.knownfiles[:] = []
mimetypes.init()
gramps_cli.load()

from gramps.cli.user import User  # noqa: E402
from gramps.gen.utils import id as gramps_id  # noqa: E402
from gramps.gen.utils.file import media_path  # noqa: E402

OUT = gramps_cli.ROOT / "crates" / "saga-gedcom" / "tests" / "data" / "gedcom"
# Gramps' GeneWeb importer reads UTF-8 only: its test file, in Latin-1, makes it raise. A UTF-8 copy is imported too.
GW_UTF8 = OUT / "exp_sample_utf8.gw"
FILES = (
    sorted((gramps_cli.UPSTREAM / "example" / "gedcom").glob("*.ged"))
    + sorted(p for p in (gramps_cli.UPSTREAM / "data" / "tests").iterdir() if p.suffix in (".ged", ".gw"))
    + [GW_UTF8]
)

REPORT = {}


def info(self, msg1, infotext, parent=None, monospaced=False):
    REPORT["message"] = msg1
    REPORT["errors"] = infotext


def notify_error(self, title, error=""):
    REPORT.setdefault("notify_error", []).append([title, error])


User.info = info
User.notify_error = notify_error


def import_gw(db, path):
    from gramps.plugins.importer.importgeneweb import importData  # noqa: PLC0415

    return importData(db, str(path), User())


def normalize(text):
    return text.replace(str(gramps_cli.ROOT), "$ROOT")


def main():
    global OUT, FILES  # noqa: PLW0603
    args = ARGS
    if "--out" in args:
        i = args.index("--out")
        OUT = Path(args[i + 1]).resolve()
        FILES = [Path(f).resolve() for f in args[:i] + args[i + 2 :]]
    OUT.mkdir(parents=True, exist_ok=True)
    latin1 = (gramps_cli.UPSTREAM / "data" / "tests" / "exp_sample.gw").read_bytes().decode("latin-1")
    GW_UTF8.write_bytes(latin1.encode("utf-8"))
    for path in FILES:
        if path.suffix == ".gw" and "--out" not in args:
            continue  # The recorded answers for GeneWeb are Saga's own: see crates/saga-gedcom/tests/gedcom_oracle.rs.
        REPORT.clear()
        gramps_id.set_det_id(None, True)
        db = gramps_cli.open_db()
        exception = None
        try:
            if path.suffix == ".gw":
                result = import_gw(db, path)
            else:
                result = gramps_cli.import_file(db, path)
        except Exception as err:  # noqa: BLE001
            result = None
            exception = type(err).__name__
        record = {
            "file": normalize(str(path)),
            "result": None if result is None else result.info,
            "exception": exception,
            "report": dict(REPORT),
            "dump": gramps_cli.dump(db),
        }
        with tempfile.TemporaryDirectory() as tmp:
            target = Path(tmp).resolve() / "export.ged"
            gramps_cli.export_file(db, target)
            text = target.read_text(encoding="utf-8").replace(str(target), "$OUT")
            record["export"] = text.replace(media_path(db) + "/", "$MEDIA/")
        db.close()
        name = path.parent.name + "-" + path.stem + ".json"
        text = json.dumps(record, ensure_ascii=False, indent=1, sort_keys=False) + "\n"
        (OUT / name).write_text(normalize(text), encoding="utf-8")
        print("wrote", name)


if __name__ == "__main__":
    main()
