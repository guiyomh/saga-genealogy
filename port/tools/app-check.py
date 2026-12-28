#!/usr/bin/env python3
"""Check how the sources of `saga-app` are arranged (`docs/architecture.md`, "Inside saga-app").

Fails if:

- a file or a folder is at the root of `src` without being named in `ROOT_FILES` or `SUBJECTS`: a source goes in the folder of its subject;
- a `model.rs`, or a file of a `model/` folder, uses GPUI: it computes, and is tested without a window;
- a model, or a file of a `components/` folder, uses a view (`view.rs`, `*_view.rs`, the main window);
- a file of `ui/` uses a subject: `ui/` knows no screen;
- a file at the root of `src` uses a folder: every folder uses it;
- a file of a subject uses the main window (`shell/`). `start/`, which opens it, may;
- modules use each other in a loop. A module and the parts in the folder of its name (`view.rs` and `view/`) count as one, and so does the main window.

There is no list of exceptions.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SRC = ROOT / "crates/saga-app/src"
ROOT_FILES = {"lib.rs", "main.rs", "background.rs", "callman.rs", "failure.rs", "i18n.rs", "open_tree.rs", "session.rs", "settings.rs"}
# The folders of `src`. A new subject is added here and in docs/architecture.md.
SUBJECTS = {"family", "media", "person", "places", "preferences", "records", "reports", "search", "sharing", "start", "todo", "tools", "tree"}
FOLDERS = SUBJECTS | {"shell", "ui"}
COMMENT = re.compile(r"^[ \t]*//.*$", re.MULTILINE)
# The tests written at the end of a source: they see all of it.
TESTS = re.compile(r"^#\[cfg\(test\)\]\nmod \w+ \{.*?^\}$", re.MULTILINE | re.DOTALL)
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


def whole(module: tuple[str, ...], files: set[tuple[str, ...]]) -> tuple[str, ...]:
    """The module that `module` is a part of: `tools::view::overview` is a part of `tools::view`, whose file is `tools/view.rs`."""
    if module[:1] == ("shell",):
        return module[:1]
    return next((module[:end] for end in range(1, len(module)) if module[:end] in files), module)


def loops(uses: dict[tuple[str, ...], set[tuple[str, ...]]]) -> list[list[tuple[str, ...]]]:
    """The groups of modules that use each other: what each one reaches, and what reaches it back."""

    def reached(start: tuple[str, ...]) -> set[tuple[str, ...]]:
        seen: set[tuple[str, ...]] = set()
        waiting = [start]
        while waiting:
            for module in uses.get(waiting.pop(), set()) - seen:
                seen.add(module)
                waiting.append(module)
        return seen

    reach = {module: reached(module) for module in uses}
    groups = {
        tuple(sorted(other for other in reach[module] if module in reach.get(other, set())))
        for module in uses
        if module in reach[module]
    }
    return [list(group) for group in sorted(groups)]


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
    files = {module_of(path) for path in sources if path.name != "mod.rs"} - {()}
    uses: dict[tuple[str, ...], set[tuple[str, ...]]] = {}
    found: dict[tuple[str, str], str] = {}
    for path in sources:
        name = path.relative_to(SRC).as_posix()
        text = TESTS.sub("", COMMENT.sub("", path.read_text(encoding="utf-8")))
        module = module_of(path)
        folder = module[0] if module else ""
        model = "model" in module[1:]
        drawn = "components" in path.relative_to(SRC).parts[:-1]
        if model and GPUI.search(text):
            found[name, "gpui"] = "a model does not use GPUI"
        for names in used(text, module):
            to = target(names, modules)
            if not to or to == module:
                continue
            part, other = whole(module, files), whole(to, files)
            if part and part != other:
                uses.setdefault(part, set()).add(other)
            pair = (name, "::".join(to))
            if (model or drawn) and (any(map(is_view, to)) or to[0] == "shell"):
                found[pair] = "a model or a component does not use a view"
            elif folder == "ui" and to[0] in FOLDERS - {"ui"}:
                found[pair] = "ui/ knows no screen"
            elif path.parent == SRC and path.name not in ("lib.rs", "main.rs") and to[0] in FOLDERS:
                found[pair] = "every folder uses the files at the root, which use none"
            elif folder in SUBJECTS - {"start"} and to[0] == "shell":
                found[pair] = "a screen does not use the main window: it sends an event"
    for source, module in sorted(found):
        errors.append(f"crates/saga-app/src/{source}: uses {module}: {found[source, module]}")
    for group in loops(uses):
        names = ", ".join("::".join(module) for module in group)
        errors.append(f"crates/saga-app/src: modules in a loop, move what they share to a module of its own: {names}")

    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    if errors:
        print('See docs/architecture.md, "Inside saga-app".', file=sys.stderr)
    print(f"{len(sources)} sources of saga-app, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
