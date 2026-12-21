#!/usr/bin/env python3
"""Check the port ledger against upstream/.

Fails if a Gramps unit has no line, if a line names a unit that is not in upstream/, if a unit has several lines, if a status or milestone is unknown, if a `verified` line has no proof, or if an `n/a` or `removed` line gives no reason.
"""

from __future__ import annotations

import sys
from collections import Counter

from ledger_lib import MILESTONES, NONE, STATUSES, discover_units, read_ledger


def main() -> int:
    units = discover_units()
    rows = read_ledger()
    errors = []

    counts = Counter(row.unit for row in rows)
    errors += [f"{unit}: {n} lines" for unit, n in sorted(counts.items()) if n > 1]
    errors += [f"{unit}: no ledger line (run port/tools/gen-ledger.py)" for unit in sorted(units - counts.keys())]
    errors += [f"{unit}: not a unit of upstream/" for unit in sorted(counts.keys() - units)]

    for row in rows:
        where = f"{row.unit} (units/{row.zone}.md)"
        if row.status not in STATUSES:
            errors.append(f"{where}: unknown status {row.status!r}")
        if row.milestone not in MILESTONES:
            errors.append(f"{where}: unknown milestone {row.milestone!r}")
        if row.status == "verified" and row.proof in ("", NONE):
            errors.append(f"{where}: verified without proof")
        if row.status in ("n/a", "removed") and row.deviations in ("", NONE):
            errors.append(f"{where}: {row.status} without a reason in the deviations column")

    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    summary = Counter(row.status for row in rows)
    status_line = ", ".join(f"{summary[s]} {s}" for s in STATUSES if summary[s])
    print(f"{len(units)} units, {len(rows)} lines ({status_line}), {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
