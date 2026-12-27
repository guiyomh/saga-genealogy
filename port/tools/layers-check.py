#!/usr/bin/env python3
"""Check that the interfaces do not change a tree themselves (`docs/architecture.md`).

Fails if a source of `saga-app` or `saga-cli` opens a transaction, changes an object, writes a setting of the tree or runs a tool that changes it: what changes a tree is a function of `saga-usecases`, which every interface calls. The tests of these crates may, to prepare a tree. Undo and redo are not looked for: they replay what a use case did. The writes of the shared tree are `saga_usecases::shared`.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
INTERFACES = ("saga-app", "saga-cli")
WRITES = {
    "opens a transaction": re.compile(r"\b(transaction_begin|with_txn|with_batch_txn)\b|\.\s*transaction\s*\("),
    "changes an object of the tree": re.compile(r"\bdb\s*\.\s*(add|commit|remove|delete)(_\w+)?\s*\("),
    "writes a setting of the tree": re.compile(
        r"\.\s*(set_metadata|set_mediapath|set_default_person_handle|set_researcher|set_name_group_mapping|set_id_prefix|set_prefixes)\s*\(|\bdb\s*\.\s*name_formats\s*=[^=]"
    ),
}
# A tool that changes the tree is run by `saga_usecases::tools`, not given the tree by an interface.
TOOLS = re.compile(
    r"\b(do_remove|rebuild|rebuild_ref_map|rebuild_gender_stat|check)\s*\(\s*(&mut\s+)?(\w+\.)?db\b"
    r"|\b(duplicaterecords::merge|check::repair|check::check|(normalizesources|normalizenames|normalizeplaces|names|places)::apply)\s*\("
)
# The shared tree: who hears of the changes, the changes of the others, the settings taken from another copy.
SHARED = re.compile(r"\.\s*(save_since|set_watch|take_settings)\s*\(|\bdb\s*\.\s*apply\s*\(")
COMMENT = re.compile(r"^[ \t]*//.*$", re.MULTILINE)


def main() -> int:
    errors = []
    files = 0
    for crate in INTERFACES:
        sources = sorted((ROOT / "crates" / crate / "src").rglob("*.rs"))
        if not sources:
            errors.append(f"crates/{crate}/src: no source found")
        files += len(sources)
        for path in sources:
            text = COMMENT.sub("", path.read_text(encoding="utf-8"))
            for what, pattern in WRITES.items():
                for match in pattern.finditer(text):
                    line = text.count("\n", 0, match.start()) + 1
                    call = "".join(match.group().split())
                    errors.append(f"{path.relative_to(ROOT)}:{line}: {what}: {call}")
            for match in TOOLS.finditer(text):
                line = text.count("\n", 0, match.start()) + 1
                call = "".join(match.group().split())
                errors.append(f"{path.relative_to(ROOT)}:{line}: runs a tool on the tree: {call}")
            for match in SHARED.finditer(text):
                line = text.count("\n", 0, match.start()) + 1
                call = "".join(match.group().split())
                errors.append(f"{path.relative_to(ROOT)}:{line}: writes the shared tree: {call}")

    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    if errors:
        print(
            "An interface shows and asks; it does not change a tree. Move the function to crates/saga-usecases/src/ (saving: edit.rs, deleting: delete.rs, files: media.rs, merging: merge.rs, settings of the tree: settings.rs, shared tree: shared.rs, tools: tools.rs) and call it from here. See docs/architecture.md, \"Where new code goes\".",
            file=sys.stderr,
        )
    print(f"{files} sources of {' and '.join(INTERFACES)}, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
