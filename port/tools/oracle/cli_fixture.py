#!/usr/bin/env python3
"""Write crates/saga-cli/tests/data/cli_oracle.json: what Gramps' command line (gramps/cli) does with a set of command lines.

Runs the real Gramps through gramps_cli.py, with deterministic handles (reset before each case) and a fixed clock. Two kinds of cases:
- `parse`: `ArgParser(["gramps", ...])` alone, then `need_gui()`; records what the parser holds;
- `cli`: what gramps/grampsapp.py does without a GUI (`print_help`, `print_usage`, `startcli`), in a fresh directory: the exit code, standard output and error, and the files written (a compressed Gramps XML file is recorded uncompressed).

Command lines use absolute paths: `$DIR` is the case's fresh directory, `$DATA` the test files of crates/saga-cli/tests/data and Gramps' examples. They become `$DIR` and `$DATA` again in the recorded text. The lines Gramps prints because this run has no GTK (missing translations directory, plugins that need GTK) are left out. Every import uses `-q`: Gramps' progress meters are not ported (see port/notes.md, M3).
"""

import contextlib
import gzip
import io
import json
import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

gramps_cli.load()

from gramps.cli.argparser import ArgParser  # noqa: E402
from gramps.cli.grampscli import startcli  # noqa: E402
from gramps.gen.utils import id as gramps_id  # noqa: E402

DATA = gramps_cli.ROOT / "crates" / "saga-cli" / "tests" / "data"
OUT = DATA / "cli_oracle.json"
EXAMPLE = gramps_cli.UPSTREAM / "example" / "gramps" / "data.gramps"
LEGACY = gramps_cli.ROOT / "crates" / "saga-gedcom" / "tests" / "data" / "header" / "legacy.ged"

PARSE = [
    [],
    ["-y"],
    ["--yes"],
    ["-q"],
    ["--quiet"],
    ["-O"],
    ["--I-am-a-wrong-argument"],
    ["-l", "family_tree_name"],
    ["-l", "a", "-t", "b"],
    ["-L", "x", "y"],
    ["-t"],
    ["-i", "a.ged"],
    ["-i", "a.ged", "-f", "gedcom", "-e", "$DIR/b.gramps", "-f", "gramps"],
    ["--imp=a.ged", "--exp", "$DIR/b.ged"],
    ["--import", "a.ged", "--format=ged"],
    ["-ia.ged", "-e$DIR/out.ged"],
    ["-qyia.ged"],
    ["--open=Tree", "-e", "$DIR/x.ged"],
    ["-O", "Tree"],
    ["-C", "New", "-i", "a.ged"],
    ["-C", "New"],
    ["-O", "Tree", "-C", "New"],
    ["-a", "report", "-p", "name=summary", "-O", "T"],
    ["-a", "bogus", "-O", "T"],
    ["-a", "tool", "-i", "a.ged"],
    ["-d", "logger", "-i", "a.ged"],
    ["-S", "-i", "a.ged"],
    ["-S"],
    ["-r", "Tree"],
    ["--remove", "T1", "-r", "T2"],
    ["-u", "-O", "T"],
    ["file.gramps"],
    ["file.gramps", "-u"],
    ["-u", "file.gramps"],
    ["-h"],
    ["-?"],
    ["--help"],
    ["--usage"],
    ["--help=x"],
    ["--he"],
    ["--o", "x"],
    ["--s"],
    ["--sm-c", "x"],
    ["--li", "x"],
    ["-Z"],
    ["-i"],
    ["--", "-i", "a.ged"],
    ["-", "-i", "a.ged"],
    ["-U", "me", "-P", "secret", "-O", "T"],
    ["--username", "me", "--password=", "-i", "a.ged"],
    ["-e", "$DIR/no/such/dir/out.ged", "-i", "a.ged"],
    ["-i", "a.ged", "-i", "b.gw", "-f", "geneweb", "-e", "$DIR/o.ged"],
]

CLI = [
    ["-q", "-i", "$DATA/min1r.ged", "-e", "$DIR/out.ged"],
    ["-q", "-i", "$DATA/min1r.ged", "-e", "$DIR/out.gramps"],
    ["-q", "-i", "$DATA/min1r.ged", "-e", "$DIR/out", "-f", "ged"],
    # The example exported to GEDCOM is left out: its media paths expand `{GRAMPS_RESOURCES}`, which Gramps' launcher always sets and a Rust test cannot (the GEDCOM oracle covers that export).
    ["-q", "-i", "$EXAMPLE", "-i", "$DATA/min1r.ged", "-e", "$DIR/out.gramps"],
    ["-q", "-i", "$LEGACY", "-e", "$DIR/out.ged"],
    ["-q", "-i", "$DIR/missing.ged", "-e", "$DIR/out.ged"],
    ["-q", "-i", "$DATA/min1r.ged", "-e", "$DIR/out.xyz"],
    ["-q", "-i", "$DATA/min1r.ged", "-f", "xyz", "-e", "$DIR/out.ged"],
    ["-q", "-O", "No such tree", "-e", "$DIR/out.ged"],
    ["-y"],
    ["-O"],
    ["--I-am-a-wrong-argument"],
    ["-l"],
    ["-t"],
    ["-L"],
    ["--help"],
    ["--usage"],
]


def substitute(argv, d):
    return [
        a.replace("$DIR", str(d))
        .replace("$DATA", str(DATA))
        .replace("$EXAMPLE", str(EXAMPLE))
        .replace("$LEGACY", str(LEGACY))
        for a in argv
    ]


def normalize(text, d):
    return (
        text.replace(str(d), "$DIR")
        .replace(str(DATA), "$DATA")
        .replace(str(EXAMPLE.parent), "$EXAMPLES")
        .replace(str(LEGACY.parent), "$LEGACYDIR")
    )


NOISE = (
    "Missing or invalid localedir",
    "No Localedir provided",
    "Plugin error (from",
)


def clean_stderr(text):
    return "".join(
        line for line in text.splitlines(keepends=True) if not line.startswith(NOISE)
    )


def parse_case(argv):
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp).resolve()
        err, out = io.StringIO(), io.StringIO()
        code = None
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(out):
            try:
                ap = ArgParser(["gramps"] + substitute(argv, d))
            except SystemExit as e:
                ap, code = None, e.code
        record = {"argv": argv, "exit": code}
        if ap is not None:
            fields = {
                k: v
                for k, v in vars(ap).items()
                if k != "args"
            }
            fields["need_gui"] = ap.need_gui()
            fields["open_after_need_gui"] = ap.open
            record["parser"] = json.loads(normalize(json.dumps(fields), d))
        record["stdout"] = normalize(out.getvalue(), d)
        record["stderr"] = normalize(clean_stderr(err.getvalue()), d)
        return record


def cli_case(argv):
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp).resolve()
        gramps_id.set_det_id(None, True)
        err, out = io.StringIO(), io.StringIO()
        code = None
        with contextlib.redirect_stderr(err), contextlib.redirect_stdout(out):
            try:
                ap = ArgParser(["gramps"] + substitute(argv, d))
                if ap.need_gui():
                    code = "gui"
                else:
                    ap.print_help()
                    ap.print_usage()
                    startcli([], ap)
            except SystemExit as e:
                code = e.code if code is None else code
        files = {}
        for path in sorted(d.iterdir()):
            data = path.read_bytes()
            if data[:2] == b"\x1f\x8b":
                data = gzip.decompress(data)
            files[path.name] = normalize(data.decode("utf-8"), d)
        return {
            "argv": argv,
            "exit": code,
            "stdout": normalize(out.getvalue(), d),
            "stderr": normalize(clean_stderr(err.getvalue()), d),
            "files": files,
        }


def main():
    # The first session scans the plugins, and prints what fails without GTK: a session run first takes that noise.
    cli_case(CLI[0])
    record = {
        "parse": [parse_case(a) for a in PARSE],
        "cli": [cli_case(a) for a in CLI],
    }
    text = json.dumps(record, ensure_ascii=False, indent=1) + "\n"
    OUT.write_text(text.replace(str(gramps_cli.ROOT), "$ROOT"), encoding="utf-8")
    print("wrote", OUT.relative_to(gramps_cli.ROOT))


if __name__ == "__main__":
    main()
