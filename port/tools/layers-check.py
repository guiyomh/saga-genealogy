#!/usr/bin/env python3
"""Check the layers of `docs/architecture.md`: the dependencies point down, and the interfaces do not change a tree themselves.

Fails if a crate depends on a crate of a layer above its own, on a crate of its own layer that `BESIDE` does not name, or on a crate reserved to another (`ONLY`); a new crate must be given its layer here and in `docs/architecture.md`. Development dependencies are not looked at: a test may prepare its tree with a crate from above.

Fails if a source of `saga-app` or `saga-cli` opens a transaction, changes an object, writes a setting of the tree or runs a tool that changes it: what changes a tree is a function of `saga-usecases`, which every interface calls. The tests of these crates may, to prepare a tree. Undo and redo are not looked for: they replay what a use case did. The writes of the shared tree are `saga_usecases::shared`.
"""

from __future__ import annotations

import re
import sys
import tomllib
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
# The layers, from the lowest: a crate uses the layers below its own.
LAYERS = (
    ("name", ("saga-i18n", "saga-date", "saga-model")),
    ("keep", ("saga-db",)),
    ("know how", ("saga-calc", "saga-reports", "saga-chart", "saga-gedcom", "saga-xml", "saga-net", "saga-transcribe")),
    ("act", ("saga-usecases",)),
    ("show", ("saga-app", "saga-cli")),
)
# The dependencies inside a layer. Adding one is a decision of the user (`.claude/rules/architecture.md`).
BESIDE = {
    "saga-date": {"saga-i18n"},
    "saga-model": {"saga-date", "saga-i18n"},
    "saga-xml": {"saga-calc"},
    "saga-gedcom": {"saga-calc"},
    "saga-net": {"saga-calc"},
    "saga-reports": {"saga-calc", "saga-chart", "saga-xml"},
}
# An outside crate that one crate alone may depend on.
ONLY = {"gpui": "saga-app", "gpui_platform": "saga-app", "gpui-component": "saga-app", "ureq": "saga-net"}
COMMENT = re.compile(r"^[ \t]*//.*$", re.MULTILINE)


def dependencies(manifest: dict) -> set[str]:
    """The dependencies of a crate, those of one system included, without the development ones."""
    names = set(manifest.get("dependencies", {}))
    for target in manifest.get("target", {}).values():
        names |= set(target.get("dependencies", {}))
    return names


def directions() -> tuple[int, list[str]]:
    """The dependencies that do not point down, and the number of crates read."""
    errors = []
    rank = {crate: level for level, (_, crates) in enumerate(LAYERS) for crate in crates}
    manifests = sorted((ROOT / "crates").glob("*/Cargo.toml"))
    for path in manifests:
        crate = path.parent.name
        where = path.relative_to(ROOT)
        if crate not in rank:
            errors.append(f"{where}: {crate} has no layer: give it one in LAYERS and in docs/architecture.md")
            continue
        for name in sorted(dependencies(tomllib.loads(path.read_text(encoding="utf-8")))):
            owner = ONLY.get(name)
            if owner and owner != crate:
                errors.append(f"{where}: depends on {name}, which only {owner} may")
            if name not in rank:
                continue
            if rank[name] > rank[crate]:
                errors.append(f"{where}: depends on {name}, of the layer \"{LAYERS[rank[name]][0]}\", above its own, \"{LAYERS[rank[crate]][0]}\"")
            elif rank[name] == rank[crate] and name not in BESIDE.get(crate, ()):
                errors.append(f"{where}: depends on {name}, of its own layer: ask the user, then name it in BESIDE")
    for crate in sorted(set(rank) - {path.parent.name for path in manifests}):
        errors.append(f"crates/{crate}: named in LAYERS, not found")
    return len(manifests), errors


def main() -> int:
    crates, errors = directions()
    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    if errors:
        print("A layer uses the layers below it, never those above. See docs/architecture.md, \"The five layers\".", file=sys.stderr)
        print(f"{crates} crates, {len(errors)} errors")
        return 1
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
    print(f"{crates} crates, {files} sources of {' and '.join(INTERFACES)}, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
