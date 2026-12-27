#!/usr/bin/env python3
"""Check that a function of Saga does not return its error as a `String` (`.claude/rules/rust.md`).

Fails if a function of a crate, outside its tests, returns `Result<_, String>`: an error has a type, which says what went wrong, converts with `?` into the error of the caller and can be matched. The interface's own sentence for the user is `saga_app::failure::Failure`.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RETURNS_STRING = re.compile(r"->\s*(?:[\w:]+::)?Result<[^;{]*?,\s*String\s*>\s*(?:where\b[^{;]*)?[{;]")
COMMENT = re.compile(r"^[ \t]*//.*$", re.MULTILINE)
TESTS = re.compile(r"^#\[cfg\(test\)\]\s*\nmod \w+ \{.*\Z", re.MULTILINE | re.DOTALL)


def main() -> int:
    errors = []
    sources = sorted(ROOT.glob("crates/*/src/**/*.rs"))
    if not sources:
        errors.append("crates/*/src: no source found")
    for path in sources:
        text = COMMENT.sub("", path.read_text(encoding="utf-8"))
        # The unit tests of a module are its last item.
        text = TESTS.sub("", text)
        for match in RETURNS_STRING.finditer(text):
            line = text.count("\n", 0, match.start()) + 1
            errors.append(f"{path.relative_to(ROOT)}:{line}: returns its error as a String")

    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    if errors:
        print(
            "An error has a type: return the error of the crate (or add a variant to it), so that the caller converts it with `?`. In saga-app, a sentence for the user is a `Failure`.",
            file=sys.stderr,
        )
    print(f"{len(sources)} sources, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
