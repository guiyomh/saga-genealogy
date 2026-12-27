#!/usr/bin/env python3
"""Check that no source of Saga grows past what a reader can hold (`.claude/rules/rust.md`).

Fails if a source of a crate has more than `CEILING` lines. The sources that were longer when the check was written are listed in `port/tools/size-known.txt` with the length they had: such a file may shrink, never grow, and leaves the list once it is under the ceiling. A file that ports one Gramps file 1:1 is as long as its model; it is listed too, so that what Saga adds goes in a module of its own.
"""

from __future__ import annotations

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
KNOWN = Path(__file__).with_name("size-known.txt")
CEILING = 1500


def known() -> dict[str, int]:
    lengths = {}
    for line in KNOWN.read_text(encoding="utf-8").splitlines():
        line = line.split("#")[0].strip()
        if line:
            length, path = line.split(maxsplit=1)
            lengths[path] = int(length)
    return lengths


def main() -> int:
    errors = []
    allowed = known()
    sources = sorted(ROOT.glob("crates/*/src/**/*.rs"))
    if not sources:
        errors.append("crates/*/src: no source found")
    seen = set()
    for path in sources:
        name = path.relative_to(ROOT).as_posix()
        lines = path.read_text(encoding="utf-8").count("\n")
        limit = allowed.get(name)
        if limit is None:
            if lines > CEILING:
                errors.append(f"{name}: {lines} lines, more than {CEILING}: cut it by subject into modules")
            continue
        seen.add(name)
        if lines > limit:
            errors.append(f"{name}: {lines} lines, it had {limit}: a file of size-known.txt does not grow, put the new code in a module of its own")
        elif lines <= CEILING:
            errors.append(f"{name}: {lines} lines, under {CEILING} now: remove its line from port/tools/size-known.txt")
    for name in sorted(set(allowed) - seen):
        errors.append(f"{name}: listed in port/tools/size-known.txt, not found")

    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    print(f"{len(sources)} sources, {len(allowed)} known to be longer than {CEILING} lines, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
