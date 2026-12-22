"""Shared logic of gen-ledger.py and ledger-check.py.

A unit is a piece of Gramps 6.0.8 tracked by one line of the ledger. Its identifier is its path, starting with `gramps/`. A unit is either one Python module (`gramps/gen/lib/date.py`) or one coherent folder, written with a trailing slash (`gramps/gen/filters/rules/person/`).

Discovery rules, applied to `upstream/gramps/`:

- every `.py` file is part of exactly one unit, except `__init__.py` files and anything under a `test` folder: Gramps tests are not units, they are ported with the unit they test and named in its proof;
- files under a folder listed in FOLDER_UNITS, or under a direct subfolder of a folder listed in SUBFOLDER_UNITS, belong to that folder's unit;
- every other `.py` file is its own unit.

The zone of a unit is the ledger file it lives in: `port/ledger/units/<zone>.md`.
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
UPSTREAM = ROOT / "upstream"
UNITS_DIR = ROOT / "port" / "ledger" / "units"

STATUSES = ("todo", "partial", "ported", "verified", "removed", "n/a")
MILESTONES = tuple(f"M{i}" for i in range(1, 10)) + ("later", "-")
NONE = "-"

# Folders tracked as a single unit (path under upstream/, trailing slash).
FOLDER_UNITS = (
    "gramps/gen/db/conversion_tools/",
    "gramps/plugins/db/bsddb/",
    "gramps/plugins/db/dbapi/",
    "gramps/plugins/gramplet/",
    "gramps/plugins/lib/maps/",
    "gramps/plugins/mapservices/",
    "gramps/plugins/quickview/",
    "gramps/plugins/sidebar/",
    "gramps/plugins/thumbnailer/",
    "gramps/plugins/view/",
    "gramps/plugins/webreport/",
    "gramps/plugins/webstuff/",
)

# Folders whose direct subfolders are each tracked as a single unit.
SUBFOLDER_UNITS = (
    "gramps/gen/filters/rules/",
    "gramps/gui/",
)

_NA_UI = "Replaced by the new user interface; see port/notes.md, Framing decisions."

# First classification of new units: (prefix, milestone, status, deviations).
# The first matching prefix wins. Existing ledger lines are never reclassified.
CLASSIFICATION = (
    # User interface: replaced, not ported.
    ("gramps/gui/", NONE, "n/a", _NA_UI),
    ("gramps/plugins/view/", NONE, "n/a", _NA_UI),
    ("gramps/plugins/sidebar/", NONE, "n/a", _NA_UI),
    # M2: model and dates.
    ("gramps/gen/lib/", "M2", "todo", NONE),
    ("gramps/gen/datehandler/", "M2", "todo", NONE),
    ("gramps/gen/utils/grampslocale.py", "M2", "todo", NONE),
    ("gramps/gen/utils/lds.py", "M2", "todo", NONE),
    # M3: Gramps XML, and the command line used to compare with Gramps.
    ("gramps/plugins/importer/importxml.py", "M3", "todo", NONE),
    ("gramps/plugins/export/exportxml.py", "M3", "todo", NONE),
    ("gramps/plugins/lib/libgrampsxml.py", "M3", "todo", NONE),
    ("gramps/plugins/lib/libplaceimport.py", "M3", "todo", NONE),
    ("gramps/gen/utils/id.py", "M3", "todo", NONE),
    ("gramps/gen/utils/unknown.py", "M3", "todo", NONE),
    ("gramps/gen/utils/file.py", "M3", "todo", NONE),
    ("gramps/cli/", "M3", "todo", NONE),
    # M4: GEDCOM, and GeneWeb import for trees coming from Geneanet.
    ("gramps/plugins/lib/libgedcom.py", "M4", "todo", NONE),
    ("gramps/plugins/importer/importgedcom.py", "M4", "todo", NONE),
    ("gramps/plugins/export/exportgedcom.py", "M4", "todo", NONE),
    ("gramps/plugins/importer/importgeneweb.py", "M4", "todo", NONE),
    ("gramps/plugins/lib/libmixin.py", "M4", "todo", NONE),
    ("gramps/gen/utils/libformatting.py", "M4", "todo", NONE),
    ("gramps/gen/utils/place.py", "M4", "todo", NONE),
    ("gramps/gen/utils/location.py", "M4", "todo", NONE),
    # M5: storage.
    ("gramps/gen/db/", "M5", "todo", NONE),
    ("gramps/plugins/db/", "M5", "todo", NONE),
    # M6: calculations and data tools.
    ("gramps/gen/relationship.py", "M6", "todo", NONE),
    ("gramps/gen/sort.py", "M6", "todo", NONE),
    ("gramps/gen/soundex.py", "M6", "todo", NONE),
    ("gramps/gen/display/", "M6", "todo", NONE),
    ("gramps/gen/filters/", "M6", "todo", NONE),
    ("gramps/gen/merge/", "M6", "todo", NONE),
    ("gramps/gen/proxy/", "M6", "todo", NONE),
    ("gramps/gen/utils/", "M6", "todo", NONE),
    ("gramps/plugins/rel/", "M6", "todo", NONE),
    ("gramps/plugins/tool/check.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/verify.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/finddupes.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/findloop.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/mergecitations.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/rebuild.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/rebuildgenderstat.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/rebuildrefmap.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/relcalc.py", "M6", "todo", NONE),
    ("gramps/plugins/tool/removeunused.py", "M6", "todo", NONE),
    # M8: report content.
    ("gramps/plugins/textreport/", "M8", "todo", NONE),
    ("gramps/plugins/drawreport/", "M8", "todo", NONE),
    ("gramps/plugins/graph/", "M8", "todo", NONE),
    ("gramps/plugins/cite/", "M8", "todo", NONE),
    ("gramps/gen/plug/report/", "M8", "todo", NONE),
    ("gramps/gen/plug/menu/", "M8", "todo", NONE),
    ("gramps/gen/plug/docgen/", "M8", "todo", NONE),
    ("gramps/plugins/lib/libholiday.py", "M8", "todo", NONE),
    ("gramps/plugins/lib/libnarrate.py", "M8", "todo", NONE),
    ("gramps/plugins/lib/librecords.py", "M8", "todo", NONE),
    ("gramps/plugins/lib/librecurse.py", "M8", "todo", NONE),
    ("gramps/plugins/lib/libsubstkeyword.py", "M8", "todo", NONE),
    ("gramps/plugins/lib/libtreebase.py", "M8", "todo", NONE),
    # Everything else: later, never removed without a decision of the user.
    ("gramps/", "later", "todo", NONE),
)

HEADER = "| Unit | Milestone | Status | Deviations | Proof |"
SEPARATOR = "|---|---|---|---|---|"
_ROW = re.compile(r"^\|(.*)\|\s*$")


@dataclass
class Row:
    unit: str
    milestone: str
    status: str
    deviations: str
    proof: str
    zone: str

    def render(self) -> str:
        cells = (f"`{self.unit}`", self.milestone, self.status, self.deviations, self.proof)
        return "| " + " | ".join(cells) + " |"


def unit_of(relpath: str) -> str | None:
    """Return the unit identifier of a file path relative to upstream/, or None if the file is not part of any unit."""
    parts = relpath.split("/")
    if not relpath.endswith(".py") or parts[-1] == "__init__.py" or "test" in parts[:-1]:
        return None
    for folder in FOLDER_UNITS:
        if relpath.startswith(folder):
            return folder
    for parent in SUBFOLDER_UNITS:
        if relpath.startswith(parent):
            rest = relpath[len(parent) :].split("/")
            if len(rest) > 1:
                return parent + rest[0] + "/"
    return relpath


def discover_units(upstream: Path = UPSTREAM) -> set[str]:
    base = upstream / "gramps"
    if not base.is_dir():
        raise SystemExit(f"error: {base} not found; run port/tools/fetch-upstream.sh first")
    units = set()
    for path in base.rglob("*.py"):
        if "__pycache__" in path.parts:
            continue
        unit = unit_of(path.relative_to(upstream).as_posix())
        if unit is not None:
            units.add(unit)
    return units


def zone_of(unit: str) -> str:
    """gramps/gen/lib/date.py -> gen-lib; gramps/gen/sort.py -> gen; gramps/version.py -> root."""
    parts = unit.rstrip("/").split("/")[1:]
    if len(parts) == 1:
        return "root"
    if parts[0] in ("gen", "plugins") and len(parts) > 2:
        return f"{parts[0]}-{parts[1]}"
    return parts[0]


def classify(unit: str) -> tuple[str, str, str]:
    for prefix, milestone, status, deviations in CLASSIFICATION:
        if unit.startswith(prefix):
            return milestone, status, deviations
    raise AssertionError(f"no classification for {unit}")


def parse_zone(path: Path) -> list[Row]:
    rows = []
    for line in path.read_text(encoding="utf-8").splitlines():
        match = _ROW.match(line.strip())
        if not match or line.strip() in (HEADER, SEPARATOR):
            continue
        cells = [cell.strip() for cell in match.group(1).split("|")]
        if len(cells) != 5:
            raise SystemExit(f"error: {path}: malformed ledger row: {line}")
        unit = cells[0].strip("`")
        rows.append(Row(unit, cells[1], cells[2], cells[3], cells[4], path.stem))
    return rows


def read_ledger(units_dir: Path = UNITS_DIR) -> list[Row]:
    rows = []
    for path in sorted(units_dir.glob("*.md")):
        rows.extend(parse_zone(path))
    return rows


def render_zone(zone: str, rows: list[Row]) -> str:
    lines = [
        f"# Ledger: {zone}",
        "",
        "Generated by `port/tools/gen-ledger.py`, which adds missing units and never overwrites the milestone, status, deviations or proof of an existing line. Edit those columns by hand. Legend and milestones: `port/ledger.md`.",
        "",
        HEADER,
        SEPARATOR,
    ]
    lines.extend(row.render() for row in sorted(rows, key=lambda r: r.unit))
    return "\n".join(lines) + "\n"
