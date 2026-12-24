#!/usr/bin/env python3
"""Write the licences of the libraries in Saga's programs: third-party.py OUTPUT.

The packages carry this file, as most of these licences ask. The libraries are those of Cargo.lock that saga-app and saga-cli use on this system; a few more than the programs hold may be named, never fewer. A library that comes without its licence's text gets the standard one, with the authors it declares; when there is none to give, the script fails, and so does the package.
"""

import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROGRAMS = {"saga-app", "saga-cli"}
LICENCE_FILE = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)", re.IGNORECASE)

MIT = """MIT License

Copyright (c) {authors}

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def libraries() -> list[dict]:
    host = re.search(r"^host: (.+)$", run("rustc", "-vV"), re.MULTILINE)[1]
    metadata = json.loads(
        run("cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", host)
    )
    packages = {p["id"]: p for p in metadata["packages"]}
    nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
    todo = [i for i in metadata["workspace_members"] if packages[i]["name"] in PROGRAMS]
    assert len(todo) == len(PROGRAMS)
    seen = set()
    while todo:
        package = todo.pop()
        if package not in seen:
            seen.add(package)
            # Not what only builds or tests them: `kind` is None for a normal dependency.
            todo += [
                d["pkg"]
                for d in nodes[package]["deps"]
                if any(k["kind"] is None for k in d["dep_kinds"])
            ]
    # The crates of the workspace have no source: they are Saga.
    found = [packages[i] for i in seen if packages[i]["source"]]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def run(*command: str) -> str:
    done = subprocess.run(command, cwd=HERE, stdout=subprocess.PIPE, check=True)
    return done.stdout.decode()


def texts(package: dict) -> list[str]:
    folder = Path(package["manifest_path"]).parent
    files = {f for f in folder.iterdir() if LICENCE_FILE.match(f.name)}
    # Some keep them in a folder.
    files |= {f for d in files if d.is_dir() for f in d.iterdir()}
    if package["license_file"]:
        files.add(folder / package["license_file"])
    found = [f.read_text(errors="replace").strip() for f in sorted(files) if f.is_file()]
    if any(found):
        return [t for t in found if t]
    licence = package["license"] or ""
    if "MIT" in re.split(r"[ /()]+", licence):
        authors = ", ".join(re.sub(r"\s*<.*?>", "", a) for a in package["authors"])
        return [MIT.format(authors=authors or f"the authors of {package['name']}")]
    if "Apache-2.0" in licence:
        return [(HERE / "Apache-2.0.txt").read_text().strip()]
    sys.exit(f"third-party.py: no licence text for {package['name']} ({licence or 'no licence'})")


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("usage: third-party.py OUTPUT")
    found = libraries()
    # The same text, once, whatever its line breaks.
    users: dict[str, tuple[str, list[str]]] = {}
    for package in found:
        for text in texts(package):
            _, names = users.setdefault(" ".join(text.split()), (text, []))
            name = f"{package['name']} {package['version']}"
            if name not in names:
                names.append(name)
    rust = MIT.format(authors="The Rust Project Contributors")
    users.setdefault(" ".join(rust.split()), (rust, []))[1].append("Rust's standard library")

    rule = "=" * 80
    lines = ["Saga uses the libraries below. The text of their licences follows the list.", ""]
    for p in found:
        address = f"https://crates.io/crates/{p['name']}/{p['version']}"
        lines.append(f"{p['name']} {p['version']}: {p['license'] or 'see its text'}, {address}")
    for text, names in users.values():
        lines += ["", rule, ", ".join(names), rule, "", text]
    Path(sys.argv[1]).write_text("\n".join(lines) + "\n")
    print(f"{len(found)} libraries, {len(users)} licence texts")


if __name__ == "__main__":
    main()
