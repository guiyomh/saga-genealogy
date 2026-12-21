"""Shared helpers of the stage 6 fixtures (`saga-calc`): Gramps' database holding `data/tests/example.gramps`, as Gramps' own tests load it, and the fixture writer.

Gramps' rule, proxy and display tests read `DATA_DIR/tests/example.gramps` through `import_as_dict`; the fixtures read the same file into Gramps' SQLite database, through `gramps_cli.py`, with deterministic handles and a fixed clock.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-calc" / "tests" / "data"

TABLES = ["Person", "Family", "Event", "Place", "Source", "Citation", "Media", "Repository", "Note", "Tag"]


def example_db():
    """`import_as_dict(EXAMPLE, User())`, into Gramps' SQLite database."""
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    return db


def write(name, data):
    """Write a fixture into crates/saga-calc/tests/data/."""
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / name
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")
