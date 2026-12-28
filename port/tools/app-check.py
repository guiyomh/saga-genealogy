#!/usr/bin/env python3
"""Check how the sources of `saga-app` are arranged (`docs/architecture.md`, "Inside saga-app").

Fails if:

- a file or a folder is at the root of `src` without being named in `ROOT_FILES` or `SUBJECTS`: a source goes in the folder of its subject;
- a `model.rs` uses GPUI: it computes, and is tested without a window;
- a `model.rs`, or a file of a `components/` folder, uses a view (`view.rs`, `*_view.rs`, the main window);
- a file of `ui/` uses a subject: `ui/` knows no screen;
- a file of a subject uses the main window (`shell/`). `start/`, which opens it, may.

The dependencies that were there when the check was written are listed in `port/tools/app-known.txt`. The list only gets shorter: a dependency that is not in it fails, and so does a line that is no longer true.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/saga-app/src"
KNOWN = Path(__file__).with_name("app-known.txt")
ROOT_FILES = {"lib.rs", "main.rs", "background.rs", "callman.rs", "failure.rs", "i18n.rs", "session.rs"}
# The folders of `src`. A new subject is added here and in docs/architecture.md.
SUBJECTS = {"family", "media", "person", "places", "preferences", "records", "reports", "search", "sharing", "start", "todo", "tools", "tree"}
FOLDERS = SUBJECTS | {"shell", "ui"}
COMMENT = re.compile(r"^[ \t]*//.*$", re.MULTILINE)
GPUI = re.compile(r"\bgpui(_component|_platform)?\b")
START = re.compile(r"(?<![\w:])(crate|super)::")
NAME = re.compile(r"\w+")


def module_of(path: Path) -> tuple[str, ...]:
    """The module a file holds: `person/sheet/mod.rs` is `person::sheet`."""
    parts = path.relative_to(SRC).with_suffix("").parts
    return parts[:-1] if parts[-1] in ("mod", "lib", "main") else parts


def tree(text: str, at: int, prefix: tuple[str, ...]) -> tuple[list[tuple[str, ...]], int]:
    """The paths written from `at`, after a `::`, with the groups `{a, b::{c, d}}` opened, and where they end."""
    if text[at : at + 1] == "{":
        found = []
        at += 1
        while at < len(text) and text[at] != "}":
            if NAME.match(text, at) or text[at] == "{":
                paths, at = tree(text, at, prefix)
                found += paths
            else:
                at += 1
        return found or [prefix], at + 1
    name = NAME.match(text, at)
    if not name:
        return [prefix], at + 1
    path = prefix if name.group() == "self" else (*prefix, name.group())
    at = name.end()
    if text.startswith("::", at):
        return tree(text, at + 2, path)
    return [path], at


def used(text: str, module: tuple[str, ...]) -> set[tuple[str, ...]]:
    """The paths of the crate that a source names, from the root of the crate."""
    found = set()
    for match in START.finditer(text):
        at = match.end()
        prefix: tuple[str, ...] = ()
        if match.group(1) == "super":
            prefix = module[:-1]
            while text.startswith("super::", at):
                prefix = prefix[:-1]
                at += len("super::")
        found.update(tree(text, at, prefix)[0])
    return found


def is_view(name: str) -> bool:
    return name == "view" or name.endswith("_view")


def target(path: tuple[str, ...], modules: set[tuple[str, ...]]) -> tuple[str, ...]:
    """The module of a path: `person::sheet::view::render` is in `person::sheet::view`."""
    while path and path not in modules:
        path = path[:-1]
    return path


def known() -> set[tuple[str, str]]:
    pairs = set()
    for line in KNOWN.read_text(encoding="utf-8").splitlines():
        line = line.split("#")[0].strip()
        if line:
            source, module = line.split()
            pairs.add((source, module))
    return pairs


def main() -> int:
    errors = []
    sources = sorted(SRC.rglob("*.rs"))
    if not sources:
        errors.append("crates/saga-app/src: no source found")
    for path in sorted(SRC.iterdir()):
        if path.name.startswith("."):
            continue
        if path.name not in (FOLDERS if path.is_dir() else ROOT_FILES):
            errors.append(f"crates/saga-app/src/{path.name}: at the root of src: put it in the folder of its subject")
    modules = {module_of(path) for path in sources}
    found: dict[tuple[str, str], str] = {}
    for path in sources:
        name = path.relative_to(SRC).as_posix()
        text = COMMENT.sub("", path.read_text(encoding="utf-8"))
        module = module_of(path)
        folder = module[0] if module else ""
        model = path.name == "model.rs"
        drawn = "components" in path.relative_to(SRC).parts[:-1]
        if model and GPUI.search(text):
            found[name, "gpui"] = "a model does not use GPUI"
        for names in used(text, module):
            to = target(names, modules)
            if not to or to == module:
                continue
            pair = (name, "::".join(to))
            if (model or drawn) and (any(map(is_view, to)) or to[0] == "shell"):
                found[pair] = "a model or a component does not use a view"
            elif folder == "ui" and to[0] in FOLDERS - {"ui"}:
                found[pair] = "ui/ knows no screen"
            elif folder in SUBJECTS - {"start"} and to[0] == "shell":
                found[pair] = "a screen does not use the main window: it sends an event"
    allowed = known()
    for pair in sorted(set(found) - allowed):
        errors.append(f"crates/saga-app/src/{pair[0]}: uses {pair[1]}: {found[pair]}")
    for source, module in sorted(allowed - set(found)):
        errors.append(f"port/tools/app-known.txt: {source} no longer uses {module}: remove the line")

    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    if errors:
        print('See docs/architecture.md, "Inside saga-app".', file=sys.stderr)
    print(f"{len(sources)} sources of saga-app, {len(allowed)} known dependencies to undo, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
