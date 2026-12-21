#!/usr/bin/env python3
"""Add a ledger line for every Gramps unit of upstream/ that has none.

Existing lines are kept as they are: their milestone, status, deviations and proof are never overwritten, and a line whose unit disappeared from upstream/ is kept and reported (ledger-check.py fails on it until it is resolved by hand). New lines get the first classification of ledger_lib.CLASSIFICATION.
"""

from __future__ import annotations

import sys
from collections import defaultdict

from ledger_lib import UNITS_DIR, Row, classify, discover_units, read_ledger, render_zone, zone_of


def main() -> int:
    units = discover_units()
    existing = read_ledger()
    known = {row.unit for row in existing}

    by_zone: dict[str, list[Row]] = defaultdict(list)
    for row in existing:
        by_zone[row.zone].append(row)

    added = 0
    for unit in sorted(units - known):
        milestone, status, deviations = classify(unit)
        zone = zone_of(unit)
        by_zone[zone].append(Row(unit, milestone, status, deviations, "-", zone))
        added += 1

    UNITS_DIR.mkdir(parents=True, exist_ok=True)
    for zone, rows in by_zone.items():
        (UNITS_DIR / f"{zone}.md").write_text(render_zone(zone, rows), encoding="utf-8")

    gone = sorted(known - units)
    print(f"{len(units)} units, {added} lines added, {len(gone)} lines for units no longer in upstream/")
    for unit in gone:
        print(f"  gone from upstream/: {unit}", file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
