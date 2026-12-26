#!/usr/bin/env python3
"""Print the notes of a release: what is new, from CHANGELOG.md and CHANGELOG.fr.md, then how to install (release-notes.md, release-notes.fr.md).

Usage: packaging/release-notes.py [version]. Without a version, that of Cargo.toml. Fails when a changelog has no section for it.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def cargo_version():
    package = (ROOT / "Cargo.toml").read_text(encoding="utf-8").split("[workspace.package]")[1]
    return re.search(r'^version = "(.*)"', package, re.M).group(1)


def section(name, version):
    """The text under the heading "## <version>", without the heading."""
    text = (ROOT / name).read_text(encoding="utf-8")
    found = re.search(rf"^## {re.escape(version)}(?: [^\n]*)?\n(.*?)(?=^## |\Z)", text, re.M | re.S)
    if not found or not found.group(1).strip():
        sys.exit(f"{name} says nothing of version {version}: give it a section \"## {version}\"")
    return found.group(1).strip()


def main():
    version = sys.argv[1] if len(sys.argv) > 1 else cargo_version()
    english = section("CHANGELOG.md", version)
    french = section("CHANGELOG.fr.md", version)
    install = {name: (ROOT / "packaging" / name).read_text(encoding="utf-8").strip() for name in ("release-notes.md", "release-notes.fr.md")}
    print(f"_Le texte en français suit l'anglais._\n\n## What is new\n\n{english}\n\n{install['release-notes.md']}\n\n---\n\n## Nouveautés\n\n{french}\n\n{install['release-notes.fr.md']}")


if __name__ == "__main__":
    main()
