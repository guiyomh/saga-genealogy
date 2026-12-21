#!/usr/bin/env python3
"""Write crates/saga-i18n/tests/data/gettext.tsv from the copied catalogues, as Gramps reads them.

Each copied `crates/saga-i18n/po/<lang>.po` is compiled with GNU `msgfmt`, as Gramps' `setup.py` does, and read with `GrampsTranslations` from gramps/gen/utils/grampstranslation.py (loaded by file path), which is Python's `gettext.GNUTranslations`. For each language the table records:

- `p`: the plural index Python's `gettext` gives for n (`GNUTranslations.plural`), for n from -3 to 130 and a few large values; `-` where Python gives a negative index;
- `g`: `sgettext(msgid, context)` for every entry of the copy, and for a msgid no catalogue holds;
- `n`: `ngettext(msgid, msgid_plural, n)` for every plural entry, for several n.

Cells escape backslash, tab, newline, carriage return and the context separator U+0004 as `\\`, `\t`, `\n`, `\r` and `\4`.
"""

import importlib.util
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "port" / "tools"))
from po_lib import COPY_DIR, LANGUAGES, parse_entries  # noqa: E402

SOURCE = ROOT / "upstream" / "gramps" / "gen" / "utils" / "grampstranslation.py"
OUT = ROOT / "crates" / "saga-i18n" / "tests" / "data" / "gettext.tsv"

spec = importlib.util.spec_from_file_location("grampstranslation", SOURCE)
gt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gt)

PLURAL_NS = list(range(-3, 131)) + [1000, 1001, 1002, 1005, 1011, 1021, 10_000, 100_001, 1_000_000, 2**40 + 2]
NGETTEXT_NS = [0, 1, 2, 3, 4, 5, 11, 12, 21, 22, 25, 101, 102, 103, 111, 1000]


def esc(text):
    return (
        text.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r").replace("\x04", "\\4")
    )


def plural_ids(text):
    """(msgid, msgid_plural) of the plural entries of a copy."""
    out = []
    for entry in parse_entries(text):
        if "\nmsgid_plural " not in "\n" + entry.text:
            continue
        lines = entry.text.split("\n")
        start = next(i for i, line in enumerate(lines) if line.startswith("msgid_plural "))
        value = gt_unquote(lines[start])
        for line in lines[start + 1 :]:
            if not line.startswith('"'):
                break
            value += gt_unquote(line)
        out.append((entry.key, value))
    return out


def gt_unquote(line):
    import ast

    return ast.literal_eval(line[line.index('"') :])


def main():
    rows = ["lang\tkind\tcontext\tmsgid\tmsgid_plural\tn\texpected"]
    with tempfile.TemporaryDirectory() as tmp:
        for lang in LANGUAGES:
            po = COPY_DIR / f"{lang}.po"
            mo = Path(tmp) / f"{lang}.mo"
            subprocess.run(["msgfmt", str(po), "-o", str(mo)], check=True)
            with open(mo, "rb") as fp:
                t = gt.GrampsTranslations(fp)
            for n in PLURAL_NS:
                index = t.plural(n)
                rows.append(f"{lang}\tp\t\t\t\t{n}\t{index if index >= 0 else '-'}")
            text = po.read_text(encoding="utf-8")
            keys = [e.key for e in parse_entries(text) if not e.obsolete]
            keys.append((None, "Saga: no such msgid"))
            keys.append(("no such context", "about"))
            for ctxt, msgid in keys:
                got = t.sgettext(msgid, ctxt or "")
                rows.append(f"{lang}\tg\t{esc(ctxt or '')}\t{esc(msgid)}\t\t\t{esc(got)}")
            for (ctxt, msgid), msgid_plural in plural_ids(text):
                assert ctxt is None, "Gramps ngettext takes no context"
                for n in NGETTEXT_NS:
                    got = t.ngettext(msgid, msgid_plural, n)
                    rows.append(f"{lang}\tn\t\t{esc(msgid)}\t{esc(msgid_plural)}\t{n}\t{esc(got)}")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(rows) + "\n", encoding="utf-8")
    version = subprocess.run(["msgfmt", "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    print(f"{len(rows) - 1} rows written to {OUT.relative_to(ROOT)} ({version}, Python {sys.version.split()[0]})")


if __name__ == "__main__":
    main()
