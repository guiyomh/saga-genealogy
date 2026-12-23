#!/usr/bin/env python3
"""Check that the interfaces do not change a tree themselves (`docs/architecture.md`).

Fails if a source of `saga-app` or `saga-cli` opens a transaction (`transaction_begin`, `with_txn`): what changes a tree is a function of `saga-usecases`, which every interface calls. The tests of these crates may open one, to prepare a tree.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
INTERFACES = ("saga-app", "saga-cli")
OPENS = re.compile(r"\b(transaction_begin|with_txn)\b")
COMMENT = re.compile(r"^\s*//")


def main() -> int:
    errors = []
    files = 0
    for crate in INTERFACES:
        sources = sorted((ROOT / "crates" / crate / "src").rglob("*.rs"))
        if not sources:
            errors.append(f"crates/{crate}/src: no source found")
        files += len(sources)
        for path in sources:
            for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
                if OPENS.search(line) and not COMMENT.match(line):
                    errors.append(f"{path.relative_to(ROOT)}:{number}: opens a transaction: {line.strip()}")

    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    if errors:
        print(
            "An interface shows and asks; it does not change a tree. Move the function that opens the transaction to crates/saga-usecases/src/ (saving: edit.rs, deleting: delete.rs, files: media.rs, merging: merge.rs) and call it from here. See docs/architecture.md, \"Where new code goes\".",
            file=sys.stderr,
        )
    print(f"{files} sources of {' and '.join(INTERFACES)}, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
