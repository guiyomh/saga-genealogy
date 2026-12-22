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
import os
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

# `-a tool`, run with `gui_stub.py` standing in for GTK (the tool modules import it) but with Gramps' own gramps/gui/plug/tool.py, which holds `cli_tool`. Gramps also lists `chtype`, `evname` and `reorder_ids`, which Saga has not ported (the test leaves their lines out).
TOOL = [
    ["-q", "-y", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=check"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=check"],
    ["-q", "-i", "$EXAMPLE", "-a", "tool", "-p", "name=verify"],
    ["-q", "-i", "$EXAMPLE", "-a", "tool", "-p", "name=verify,oldage=40,estimate_age=1,bogus=2,hwdif=x, yngmar = 30 "],
    ["-q", "-i", "$EXAMPLE", "-a", "tool", "-p", "name=rebuild"],
    ["-q", "-i", "$EXAMPLE", "-a", "tool", "-p", "name=rebuild_refmap"],
    ["-q", "-i", "$EXAMPLE", "-a", "tool", "-p", "name=rebuild_genstats"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=verify,show=all"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=verify,show=oldage"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=verify,show=estimate_age"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=verify,show=invdate"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=verify,show=id"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=check,show=all"],
    ["-q", "-y", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=check,show=nothing"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "name=nosuch"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "check"],
    ["-q", "-i", "$DATA/min1r.ged", "-a", "tool", "-p", "id=I1"],
]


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


# Command lines that read or reset the preferences, run in this order in one process, as `-c` changes the preferences in memory.
CONFIG = [
    ["-s"],
    ["--show"],
    ["-c", "behavior.autoload"],
    ["-c", "behavior.autoload:True"],
    ["-c", "behavior.autoload"],
    ["-c", "behavior.autoload:DEFAULT"],
    ["-c", "behavior.generation-depth:20", "-c", "behavior.generation-depth"],
    ["-c", "preferences.name-format:x"],
    ["-c", "no.such"],
    ["-c", "nodot"],
    ["-c", ""],
    ["-c", "behavior.check-for-addon-update-types:abc"],
    ["-c", "geography.center-lon:2.5", "-c", "geography.center-lon"],
    ["-c", "interface.view:0", "-i", "file.ged"],
    ["--config=behavior.welcome:7", "-s"],
    ["-c", "no.such", "-i", "file.ged"],
    ["-D", "P"],
    ["-D", "A"],
    ["-D", "F"],
    ["-D", "X"],
    ["-D", "Z"],
    ["-D", "E"],
    ["-D", "Q"],
    ["--default=PF"],
]

# Files made under the user directories before each `-D`, relative to `GRAMPSHOME` (where the oracle's GLib directories are too).
CONFIG_FILES = [
    "gramps/gramps60/gramps.ini",
    "gramps/gramps60/custom_filters.xml",
    "gramps/gramps60/notes.txt",
    "gramps/gramps60/noext",
    "gramps/gramps60/.hidden.txt",
    "gramps/gramps60/plugins/p.py",
    "gramps/report_options.xml",
    "gramps/upgrade.zip",
    "gramps/notes.txt",
    "gramps/thumb/t.png",
    "gramps/css/a.css",
    "gramps/maps/m.png",
    "gramps/sub/keep.txt",
]


def config_case(argv):
    from gramps.gen.config import config  # noqa: PLC0415

    home = Path(os.environ["GRAMPSHOME"]).resolve()
    user = home / "gramps"
    if any(a.startswith("-D") or a.startswith("--default") for a in argv):
        shutil.rmtree(user, ignore_errors=True)
        for rel in CONFIG_FILES:
            path = home / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(rel, encoding="utf-8")
    err, out = io.StringIO(), io.StringIO()
    code, exception = None, None
    with contextlib.redirect_stderr(err), contextlib.redirect_stdout(out):
        try:
            ArgParser(["gramps"] + argv)
        except SystemExit as e:
            code = e.code
        except Exception as e:  # noqa: BLE001
            exception = type(e).__name__
    left = sorted(str(p.relative_to(home)) for p in home.rglob("*") if p.is_file() and str(p.relative_to(home)).startswith("gramps/"))

    def norm(text):
        return text.replace(config.filename, "$INIFILE").replace(str(home), "$HOME")

    record = {"argv": argv, "exit": code, "stdout": norm(out.getvalue()), "stderr": norm(clean_stderr(err.getvalue()))}
    if exception:
        record["exception"] = exception
    if any(a.startswith("-D") or a.startswith("--default") for a in argv):
        record["files"] = left
    return record


def main():
    # The first session scans the plugins, and prints what fails without GTK: a session run first takes that noise.
    cli_case(CLI[0])
    record = {
        "parse": [parse_case(a) for a in PARSE],
        "cli": [cli_case(a) for a in CLI],
        "config_files": CONFIG_FILES,
        "config": [config_case(a) for a in CONFIG],
    }
    import gui_stub  # noqa: PLC0415

    gui_stub.install(real=("gramps.gui.plug.tool",))
    # `check` asks a question first: the case without `-y` reads an empty answer, as a test does.
    real_stdin = sys.stdin
    sys.stdin = io.StringIO("")
    record["tool"] = [cli_case(a) for a in TOOL]
    sys.stdin = real_stdin
    text = json.dumps(record, ensure_ascii=False, indent=1) + "\n"
    OUT.write_text(text.replace(str(gramps_cli.ROOT), "$ROOT"), encoding="utf-8")
    print("wrote", OUT.relative_to(gramps_cli.ROOT))


if __name__ == "__main__":
    main()
